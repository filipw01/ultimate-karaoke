//! Port of `MonitorMixerTests.cs`: both callbacks are driven by hand, interleaved in time, with drift and bursts.
use s3_mics::monitor::MonitorMixer;
use s3_mics::pipeline::{ChannelSide, MicInput, MicPipeline};
use std::f64::consts::TAU;
use std::sync::Arc;

fn mic(side: ChannelSide, rate: f64) -> Arc<MicInput> {
    let p = MicPipeline::new(1, side, rate);
    p.input().set_threshold(0.0);
    p.input().clone()
}

fn feed(m: &MicInput, hz: f64, amp: f64, frames: usize) {
    let mut block = vec![0f32; frames * 2];
    for i in 0..frames {
        block[2 * i] = (amp * (TAU * hz * i as f64 / m.sample_rate_hz()).sin()) as f32;
    }
    m.process(&block, frames, 2, &mut vec![0f32; frames]);
}

#[test]
fn resamples_mic_into_output_with_gain() {
    let m = mic(ChannelSide::Left, 48000.0);
    feed(&m, 440.0, 0.5, 48000);
    let mut mixer = MonitorMixer::new(44100.0, 0, &[m]);
    mixer.controls(0).set_gain(0.5);
    let mut out = vec![0f32; 1024];
    mixer.on_output(&mut out, 512, 2);
    let rms = (out.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / out.len() as f64).sqrt();
    assert!((0.12..=0.22).contains(&rms), "{rms}");
    assert_eq!(out[0], out[1]);
}

#[test]
fn started_before_enough_mic_data_outputs_silence_then_the_mic() {
    let m = mic(ChannelSide::Left, 48000.0);
    feed(&m, 440.0, 0.5, 100);
    let mut mixer = MonitorMixer::new(44100.0, 0, &[m.clone()]);
    let mut out = vec![0f32; 512];
    mixer.on_output(&mut out, 256, 2);
    assert!(out.iter().all(|v| *v == 0.0));
    feed(&m, 440.0, 0.5, 4800);
    mixer.on_output(&mut out, 256, 2);
    assert!(out.iter().any(|v| *v != 0.0));
}

/// Mic and output as two devices with their own clocks; returns what is heard from second 2 on.
struct Live<'a> {
    mic_rate: f64,
    mic_block: usize,
    out_blocks: &'a [usize],
    seconds: f64,
    late_every: usize,
    late_sec: f64,
    pause_every: usize,
    pause_sec: f64,
}

impl Default for Live<'_> {
    fn default() -> Self {
        Live { mic_rate: 48000.0, mic_block: 64, out_blocks: &[512], seconds: 30.0, late_every: 0, late_sec: 0.0, pause_every: 0, pause_sec: 0.0 }
    }
}

impl Live<'_> {
    fn run(&self) -> Vec<f32> {
        let m = mic(ChannelSide::Left, 48000.0);
        let mut mixer = MonitorMixer::new(48000.0, 0, &[m.clone()]);
        let mut heard = vec![];
        let mut inb = vec![0f32; self.mic_block * 2];
        let mut scratch = vec![0f32; self.mic_block];
        let mut out = vec![0f32; 8192];
        let (mut frames, mut t_in, mut t_out, mut calls, mut paused_until) = (0usize, 0.0, 0.0, 0usize, 0.0);
        while f64::min(t_in, t_out) < self.seconds {
            if t_in <= t_out && t_out >= paused_until {
                for i in 0..self.mic_block {
                    inb[2 * i] = (0.5 * (TAU * 440.0 * (frames + i) as f64 / 48000.0).sin()) as f32;
                }
                frames += self.mic_block;
                m.process(&inb, self.mic_block, 2, &mut scratch);
                t_in += self.mic_block as f64 / self.mic_rate;
            } else {
                let block = self.out_blocks[calls % self.out_blocks.len()];
                let o = &mut out[..block * 2];
                o.fill(0.0);
                mixer.on_output(o, block, 2);
                if t_out >= 2.0 {
                    heard.extend(o.iter().step_by(2));
                }
                calls += 1;
                if self.pause_every > 0 && calls % self.pause_every == 0 {
                    paused_until = t_out + self.pause_sec;
                }
                t_out += block as f64 / 48000.0;
                if self.late_every > 0 && calls % self.late_every == 0 {
                    t_in -= self.late_sec;
                }
            }
        }
        heard
    }
}

/// Runs of 8 samples at exactly 0 inside a steady tone.
fn dropouts(s: &[f32]) -> usize {
    let (mut count, mut run) = (0, 0);
    for v in s {
        run = if *v == 0.0 { run + 1 } else { 0 };
        count += (run == 8) as usize;
    }
    count
}

fn clicks(s: &[f32]) -> usize {
    s.windows(2).filter(|w| (w[1] - w[0]).abs() > 0.1).count()
}

#[test]
fn output_asks_for_varying_amounts_at_most_one_click_while_it_learns() {
    let c = clicks(&Live { out_blocks: &[512, 512, 1024, 256, 512, 2048, 512], ..Default::default() }.run());
    assert!(c <= 1, "{c}");
}

#[test]
fn mic_held_up_clicks_only_while_it_learns() {
    let c = clicks(&Live { seconds: 60.0, pause_every: 300, pause_sec: 0.015, ..Default::default() }.run());
    assert!(c <= 3, "{c}");
}

#[test]
fn late_callbacks_no_clicks() {
    assert_eq!(0, clicks(&Live { late_every: 200, late_sec: 0.02, ..Default::default() }.run()));
}

#[test]
fn live_blocks_no_dropouts() {
    for (mic_block, out_block) in [(512, 256), (1024, 256), (256, 512)] {
        let heard = Live { mic_block, out_blocks: &[out_block], seconds: 10.0, ..Default::default() }.run();
        assert_eq!(0, dropouts(&heard), "{mic_block}/{out_block}");
    }
}

#[test]
fn clock_drift_no_dropouts() {
    for mic_rate in [47990.0, 48010.0] {
        let heard = Live { mic_rate, mic_block: 256, out_blocks: &[256], seconds: 120.0, ..Default::default() }.run();
        assert_eq!(0, dropouts(&heard), "{mic_rate}");
    }
}

#[test]
fn muted_outputs_silence() {
    let m = mic(ChannelSide::Left, 44100.0);
    feed(&m, 440.0, 0.5, 44100);
    let mut mixer = MonitorMixer::new(44100.0, 0, &[m]);
    mixer.controls(0).set_muted(true);
    let mut out = vec![0f32; 512];
    mixer.on_output(&mut out, 256, 2);
    assert!(out.iter().all(|v| *v == 0.0));
}

#[test]
fn channel_offset_writes_only_that_pair() {
    let m = mic(ChannelSide::Left, 44100.0);
    feed(&m, 440.0, 0.5, 44100);
    let mut mixer = MonitorMixer::new(44100.0, 2, &[m]);
    let mut out = vec![0f32; 512];
    mixer.on_output(&mut out, 128, 4);
    assert!(out.chunks(4).all(|f| f[0] == 0.0 && f[1] == 0.0));
    assert!(out.chunks(4).any(|f| f[2] != 0.0));
}
