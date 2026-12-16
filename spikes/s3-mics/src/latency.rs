//! Tone start → recognised note: computed on generated audio, on a real-time clock, and through a speaker and a mic
//! (port of `Monitor/LatencyTest.cs`).
use crate::engine::{self, ANALYZE_PERIOD};
use crate::pipeline::{ChannelSide, MicPipeline};
use crate::pitch::hz_to_midi;
use crate::portaudio::Backend;
use std::f64::consts::TAU;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::thread;
use std::time::{Duration, Instant};

/// Milliseconds of audio between the tone's first sample and the analysis that reports it, in sample time (no clocks).
/// `phase` shifts the tone against the 33 ms analysis grid. Port of `PitchPathDelayTests`.
pub fn analysis_delay_ms(rate: f64, block: usize, phase: usize, hz: f64) -> Option<f64> {
    let analyze_every = (rate * 0.033).round() as usize;
    let mut p = MicPipeline::new(1, ChannelSide::Mono, rate);
    p.input().set_threshold(0.0);
    let expected = hz_to_midi(hz).round_ties_even();
    let tone_start = rate as usize + phase;
    let (mut buf, mut scratch) = (vec![0f32; block * 2], vec![0f32; block]);
    let (mut sample, mut next) = (0usize, analyze_every);
    while sample < 3 * rate as usize {
        for i in 0..block {
            let n = sample + i;
            let v = if n < tone_start { 0.0 } else { (0.5 * (TAU * hz * n as f64 / rate).sin()) as f32 };
            buf[2 * i] = v;
            buf[2 * i + 1] = v;
        }
        p.input().process(&buf, block, 2, &mut scratch);
        sample += block;
        while sample >= next {
            p.analyze();
            if (p.last_midi_note() - expected).abs() < 0.5 {
                return Some((sample - tone_start) as f64 / rate * 1000.0);
            }
            next += analyze_every;
        }
    }
    None
}

/// The same with threads and clocks as in the app: a "device" thread delivers blocks in real time, the analysis thread
/// ticks every 33 ms. Milliseconds from the tone's first sample leaving the "microphone" to the report, per trial.
pub fn real_time_delay_ms(rate: f64, block: usize, trials: usize, hz: f64) -> Vec<f64> {
    let mut pipe = MicPipeline::new(1, ChannelSide::Mono, rate);
    pipe.input().set_threshold(0.003);
    let input = pipe.input().clone();
    let stop = Arc::new(AtomicBool::new(false));
    let start = Instant::now();
    // The tone sounds for 400 ms in every 1,037 ms (37 ms: the trials walk across the 33 ms grid).
    let (period, length) = ((rate * 1.037) as usize, (rate * 0.4) as usize);
    let device = thread::spawn({
        let stop = stop.clone();
        move || {
            let (mut buf, mut scratch) = (vec![0f32; block], vec![0f32; block]);
            let mut n = 0usize;
            while !stop.load(Relaxed) {
                for (i, b) in buf.iter_mut().enumerate() {
                    let t = (n + i) % period;
                    *b = if t >= period - length { (0.3 * (TAU * hz * t as f64 / rate).sin()) as f32 } else { 0.0 };
                }
                n += block;
                // A block arrives once it has been recorded.
                thread::sleep((start + Duration::from_secs_f64(n as f64 / rate)).saturating_duration_since(Instant::now()));
                input.process(&buf, block, 1, &mut scratch);
            }
        }
    });
    let mut out = vec![];
    let (mut heard, mut trial) = (false, 0usize);
    let expected = hz_to_midi(hz).round_ties_even();
    engine::ticks(&stop, || {
        let s = pipe.analyze();
        let now = start.elapsed().as_secs_f64();
        let on = s.midi_note == expected;
        if on && !heard {
            let onset = (trial * period + period - length) as f64 / rate;
            out.push((now - onset) * 1000.0);
            trial += 1;
        }
        heard = on;
        if out.len() == trials {
            stop.store(true, Relaxed);
        }
    });
    device.join().unwrap();
    out
}

pub struct AirOptions<'a> {
    pub output: &'a str,
    pub input: &'a str,
    pub side: ChannelSide,
    pub input_gain: f64,
    /// Peak of the tone, 0–1 (DJ plays 0.8; here it stays quiet).
    pub amplitude: f32,
    pub trials: usize,
    /// Output buffer asked for; 0 = the device's low default.
    pub output_latency_sec: f64,
}

pub struct AirResult {
    /// Trigger → recognised A4, as DJ measures it.
    pub trials_ms: Vec<f64>,
    /// DAC time of the tone's first sample → recognised A4: without the output buffer, as reported by the driver.
    pub from_dac_ms: Vec<f64>,
    pub level: f64,
    pub output_latency_ms: f64,
    pub input_latency_ms: f64,
}

/// A4 on the output, the game's own pitch path on the mic, the time until it says A4.
pub fn through_the_air(backend: &Backend, o: &AirOptions) -> Result<AirResult, String> {
    const TONE_SEC: f64 = 0.3;
    let info = backend.find(o.input).ok_or("mic not found")?;
    let out_rate = backend.find(o.output).ok_or("output not found")?.default_sample_rate_hz;
    let mut pipe = MicPipeline::new(0, o.side, info.default_sample_rate_hz);
    pipe.input().set_input_gain(o.input_gain);
    pipe.input().set_threshold(0.0);

    let len = (out_rate * TONE_SEC) as usize;
    let fade = (out_rate * 0.005) as usize;
    let pos = Arc::new(AtomicUsize::new(usize::MAX));
    let dac = Arc::new(AtomicU64::new(0));
    let (p2, d2, amp) = (pos.clone(), dac.clone(), o.amplitude);
    let input = backend.open_input(&info.id, 2, engine::fan_out(vec![pipe.input().clone()])).map_err(|e| e.to_string())?;
    let output = backend
        .open_output_buffered(o.output, 0, o.output_latency_sec, Box::new(move |out, _, channels, time| {
            let mut pos = p2.load(Relaxed);
            if pos >= len {
                return;
            }
            if pos == 0 {
                d2.store(time.output_dac.to_bits(), Relaxed);
            }
            for f in out.chunks_exact_mut(channels) {
                if pos >= len {
                    break;
                }
                let env = (pos.min(len - pos) as f32 / fade as f32).min(1.0);
                let v = amp * env * (TAU * 440.0 * pos as f64 / out_rate).sin() as f32;
                f[0] += v;
                f[1] += v;
                pos += 1;
            }
            p2.store(pos, Relaxed);
        }))
        .map_err(|e| e.to_string())?;
    thread::sleep(Duration::from_millis(500));

    let mut r = AirResult { trials_ms: vec![], from_dac_ms: vec![], level: 0.0, output_latency_ms: output.latency_sec * 1000.0, input_latency_ms: input.latency_sec * 1000.0 };
    for _ in 0..o.trials {
        pipe.reset();
        analyze_until(&mut pipe, false, 1.0);
        let trigger = Instant::now();
        pos.store(0, Relaxed);
        if analyze_until(&mut pipe, true, 1.2) {
            let ms = trigger.elapsed().as_secs_f64() * 1000.0;
            if (30.0..=1200.0).contains(&ms) {
                r.trials_ms.push(ms);
                r.from_dac_ms.push((output.time() - f64::from_bits(dac.load(Relaxed))) * 1000.0);
                r.level = r.level.max(pipe.input().level_rms());
            }
        }
        thread::sleep(Duration::from_millis(500));
    }
    Ok(r)
}

fn analyze_until(pipe: &mut MicPipeline, tone: bool, timeout_sec: f64) -> bool {
    let (start, stop) = (Instant::now(), AtomicBool::new(false));
    let mut found = false;
    let _ = ANALYZE_PERIOD;
    engine::ticks(&stop, || {
        pipe.analyze();
        found = ((pipe.last_midi_note() - 69.0).abs() < 0.5) == tone;
        if found || start.elapsed().as_secs_f64() > timeout_sec {
            stop.store(true, Relaxed);
        }
    });
    found
}
