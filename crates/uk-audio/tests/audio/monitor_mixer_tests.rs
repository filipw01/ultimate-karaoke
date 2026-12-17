//! Port of `MonitorMixerTests.cs`.

use std::sync::Arc;

use uk_audio::dsp::SoftLimiter;
use uk_audio::mics::MicPipeline;
use uk_audio::monitor::MonitorMixer;
use uk_core::players::MicChannelSide::Left;

use crate::support::{FakeBackend, device, interleave, pipeline, process, tone};

fn backend(rate: f64) -> Arc<FakeBackend> {
    Arc::new(FakeBackend::new(vec![device("out", 0, 2, rate)]))
}

/// Mic 1 is the pipeline's player.
fn started(backend: &Arc<FakeBackend>, channel_offset: usize, mic: &MicPipeline) -> MonitorMixer {
    let mut mixer = MonitorMixer::new(backend.clone());
    mixer.start("out", channel_offset, &[mic.input().clone()]);
    mixer
}

fn feed(mic: &MicPipeline, hz: f64, amplitude: f64, frames: usize) {
    let left = tone(hz, mic.input().sample_rate_hz(), frames, amplitude);
    process(mic.input(), &interleave(&left, &vec![0.0; frames]), 2);
}

#[test]
fn resamples_mic_into_output_with_gain() {
    let backend = backend(44100.0);
    let mic = pipeline(1, Left, 48000.0);
    feed(&mic, 440.0, 0.5, 48000); // one second of tone at the mic's rate
    let mut mixer = started(&backend, 0, &mic);
    mixer.open_if_audible();
    mixer.set_gain(1, 0.5);

    let out = backend.pull(512, 2);

    let rms = (out.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / out.len() as f64).sqrt();
    assert!((0.12..=0.22).contains(&rms), "{rms}"); // 0.5 amplitude × 0.5 gain: a sine's RMS is 0.177
    assert_eq!(out[0], out[1], "the stereo pair gets the same signal");
}

/// The left channel of 4096 frames with these mics, all at one MIX.
fn play(mix: f64, amplitudes: &[f64]) -> Vec<f32> {
    let backend = backend(48000.0);
    let mics: Vec<MicPipeline> = (1..).zip(amplitudes).map(|(id, _)| pipeline(id, Left, 48000.0)).collect();
    let inputs: Vec<_> = mics.iter().map(|m| m.input().clone()).collect();
    mics.iter().zip(amplitudes).for_each(|(mic, amplitude)| feed(mic, 440.0, *amplitude, 48000));
    let mut mixer = MonitorMixer::new(backend.clone());
    mixer.start("out", 0, &inputs);
    inputs.iter().for_each(|i| mixer.set_gain(i.player_id(), mix));
    mixer.open_if_audible();
    backend.pull(4096, 2).into_iter().step_by(2).collect()
}

#[test]
fn a_mix_above_a_hundred_percent_makes_a_quiet_mic_louder() {
    let top = play(10.0, &[0.03]).into_iter().fold(0.0, f32::max);
    assert!((0.28..=0.31).contains(&top), "{top}"); // 0.03 × +20 dB
}

#[test]
fn shouting_or_several_mics_stay_below_the_ceiling() {
    for (mix, amplitudes) in [(31.6, &[0.5][..]), (1.0, &[0.9, 0.9])] {
        let played = play(mix, amplitudes);
        let top = played.iter().fold(0.0, |top: f32, v| top.max(v.abs()));
        assert!((SoftLimiter::KNEE..=SoftLimiter::CEILING + 1e-6).contains(&top), "{top}");
        // Turned down, not clipped: a sine is within 1 % of its top for 9 % of the time, a clipped one for most of it.
        let settled = &played[500..];
        let at_the_top = settled.iter().filter(|v| v.abs() > 0.99 * top).count() as f64 / settled.len() as f64;
        assert!(at_the_top <= 0.15, "{at_the_top}");
    }
}

/// Regression in DJ (song replay): the monitor opened 2 ms after the mics, before its lead existed.
#[test]
fn started_before_enough_mic_data_outputs_silence_then_the_mic() {
    let backend = backend(44100.0);
    let mic = pipeline(1, Left, 48000.0);
    feed(&mic, 440.0, 0.5, 100);
    let mut mixer = started(&backend, 0, &mic);
    mixer.open_if_audible();

    assert!(backend.pull(256, 2).iter().all(|v| *v == 0.0));

    feed(&mic, 440.0, 0.5, 4800);
    assert!(backend.pull(256, 2).iter().any(|v| *v != 0.0));
}

/// What happens to the two devices' callbacks over time.
struct Live<'a> {
    /// Frames per second the mic really delivers; it says 48,000.
    mic_rate: f64,
    mic_block: usize,
    /// The amounts the output asks for, in turn.
    out_blocks: &'a [usize],
    seconds: f64,
    /// Every so many output calls one comes late: the mic has written this much more by then.
    late: Option<(usize, f64)>,
    /// Every so many output calls the mic's callback is held up this long; its blocks then come in one burst.
    mic_pause: Option<(usize, f64)>,
}

impl Live<'_> {
    const STEADY: Live<'static> =
        Live { mic_rate: 48000.0, mic_block: 64, out_blocks: &[512], seconds: 30.0, late: None, mic_pause: None };

    /// Both callbacks in the order of their times; the left channel from second 2 on.
    fn run(&self) -> Vec<f32> {
        let backend = backend(48000.0);
        let mic = pipeline(1, Left, 48000.0);
        let mut mixer = started(&backend, 0, &mic);
        mixer.open_if_audible();

        let (mut heard, mut recorded, mut calls) = (vec![], 0, 0);
        let (mut t_in, mut t_out, mut paused_until) = (0.0, 0.0, 0.0);
        while f64::min(t_in, t_out) < self.seconds {
            if t_in <= t_out && t_out >= paused_until {
                // A block is delivered once it has been recorded.
                let block: Vec<f32> = (recorded..recorded + self.mic_block)
                    .flat_map(|i| [(0.5 * (std::f64::consts::TAU * 440.0 * i as f64 / 48000.0).sin()) as f32, 0.0])
                    .collect();
                recorded += self.mic_block;
                process(mic.input(), &block, 2);
                t_in += self.mic_block as f64 / self.mic_rate;
            } else {
                let block = self.out_blocks[calls % self.out_blocks.len()];
                let out = backend.pull(block, 2);
                if t_out >= 2.0 {
                    heard.extend(out.iter().step_by(2));
                }
                calls += 1;
                if let Some((every, sec)) = self.mic_pause
                    && calls % every == 0
                {
                    paused_until = t_out + sec;
                }
                t_out += block as f64 / 48000.0;
                if let Some((every, sec)) = self.late
                    && calls % every == 0
                {
                    t_in -= sec;
                }
            }
        }
        heard
    }
}

/// A 440 Hz tone never has 8 samples in a row at exactly 0: such a run is silence the reader played because it had
/// overtaken the writer, heard as a metallic voice.
fn dropouts(samples: &[f32]) -> usize {
    samples.chunk_by(|a, b| (*a == 0.0) == (*b == 0.0)).filter(|run| run[0] == 0.0 && run.len() >= 8).count()
}

/// A 440 Hz tone at 0.5 moves at most about 0.03 between two samples: a bigger step is a click.
fn clicks(samples: &[f32]) -> usize {
    samples.windows(2).filter(|w| (w[1] - w[0]).abs() > 0.1).count()
}

/// Found live in DJ: 43 jumps in a two-minute song with 64-frame mic blocks. The first unusually large block may still
/// catch it out; after that the lead covers it.
#[test]
fn output_asks_for_varying_amounts_at_most_one_click_while_it_learns() {
    let heard = Live { out_blocks: &[512, 512, 1024, 256, 512, 2048, 512], ..Live::STEADY }.run();
    assert!(clicks(&heard) <= 1, "{}", clicks(&heard));
}

/// Found live in DJ: one jump per garbage collection. There is none here, but a busy system holds callbacks up too.
#[test]
fn mic_held_up_by_pauses_clicks_only_while_it_learns() {
    let heard = Live { seconds: 60.0, mic_pause: Some((300, 0.015)), ..Live::STEADY }.run();
    assert!(clicks(&heard) <= 3, "{}", clicks(&heard));
}

#[test]
fn late_callbacks_no_clicks() {
    assert_eq!(0, clicks(&Live { late: Some((200, 0.02)), ..Live::STEADY }.run()));
}

#[test]
fn live_blocks_no_dropouts() {
    for (mic_block, out_block) in [(512, 256), (1024, 256), (256, 512)] {
        let heard = Live { mic_block, out_blocks: &[out_block], seconds: 10.0, ..Live::STEADY }.run();
        assert_eq!(0, dropouts(&heard), "mic {mic_block}, output {out_block}");
    }
}

#[test]
fn clock_drift_no_dropouts() {
    // 0.02 % slow: the reader catches up with the writer. Fast: it falls behind until the ring overflows.
    for mic_rate in [47990.0, 48010.0] {
        let heard = Live { mic_rate, mic_block: 256, out_blocks: &[256], seconds: 120.0, ..Live::STEADY }.run();
        assert_eq!(0, dropouts(&heard), "{mic_rate}");
    }
}

#[test]
fn muted_outputs_silence() {
    let backend = backend(44100.0);
    let mic = pipeline(1, Left, 44100.0);
    feed(&mic, 440.0, 0.5, 44100);
    let mut mixer = started(&backend, 0, &mic);
    mixer.open_if_audible();
    mixer.set_muted(1, true);

    assert!(backend.pull(256, 2).iter().all(|v| *v == 0.0));
}

/// DJ's reason was its garbage collector in the output's callback. An output nobody needs is still better left closed.
#[test]
fn no_audible_mic_opens_no_output_until_one_is() {
    let backend = backend(44100.0);
    let mic = pipeline(1, Left, 48000.0);
    let mut mixer = started(&backend, 0, &mic);
    mixer.set_muted(1, true);
    mixer.open_if_audible();
    assert!(backend.output.lock().unwrap().is_none());
    assert!(mixer.is_running());

    mixer.set_muted(1, false);
    mixer.set_gain(1, 0.0);
    mixer.open_if_audible();
    assert!(backend.output.lock().unwrap().is_none());

    mixer.set_gain(1, 0.8);
    mixer.open_if_audible();
    assert!(backend.output.lock().unwrap().is_some());
}

#[test]
fn channel_offset_writes_only_that_pair() {
    let backend = backend(44100.0);
    let mic = pipeline(1, Left, 44100.0);
    feed(&mic, 440.0, 0.5, 44100);
    let mut mixer = started(&backend, 2, &mic);
    mixer.open_if_audible();

    let out = backend.pull(128, 4);

    assert!(out.chunks(4).all(|f| f[0] == 0.0 && f[1] == 0.0));
    assert!(out.chunks(4).any(|f| f[2] != 0.0));
    assert_eq!(2, backend.output_options.lock().unwrap().unwrap().channel_offset);
}

#[test]
fn a_refused_output_is_not_tried_again() {
    let mut refusing = FakeBackend::new(vec![device("out", 0, 2, 48000.0)]);
    refusing.refusing.push("out".into());
    let mic = pipeline(1, Left, 48000.0);
    let mut mixer = started(&Arc::new(refusing), 0, &mic);
    assert!(mixer.is_running());
    mixer.open_if_audible();
    assert!(!mixer.is_running());

    mixer.start("not there", 0, &[mic.input().clone()]);
    assert!(!mixer.is_running());
}

/// Its ring would otherwise be played round and round while the song goes on.
#[test]
fn an_unplugged_mic_is_silent_and_is_heard_again_when_it_is_back() {
    let backend = backend(48000.0);
    let mic = pipeline(1, Left, 48000.0);
    let mut mixer = started(&backend, 0, &mic);
    mixer.open_if_audible();
    let live = |feeding: bool, blocks: usize| -> Vec<f32> {
        (0..blocks)
            .flat_map(|_| {
                if feeding {
                    feed(&mic, 440.0, 0.5, 512);
                }
                backend.pull(512, 2)
            })
            .collect()
    };
    let is_silent = |samples: &[f32]| samples.iter().all(|s| *s == 0.0);
    assert!(!is_silent(&live(true, 20)));
    live(false, 8);
    assert!(is_silent(&live(false, 50)));
    live(true, 6);
    let back = live(true, 20);
    assert!(!is_silent(&back));
    assert_eq!(0, dropouts(&back.iter().step_by(2).copied().collect::<Vec<_>>()));
}
