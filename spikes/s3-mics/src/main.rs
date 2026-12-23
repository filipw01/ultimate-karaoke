use s3_mics::engine::{MicEngine, MicSlot};
use s3_mics::latency::{self, AirOptions};
use s3_mics::pipeline::{ChannelSide, PitchSample};
use s3_mics::portaudio::{Backend, DeviceInfo};
use s3_mics::replay::{pitch_sequence, synthetic_singer};
use s3_mics::rt_alloc::{self, RtAlloc};
use s3_mics::wav;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[global_allocator]
static ALLOC: RtAlloc = RtAlloc;

const USAGE: &str = "s3-mics devices
s3-mics delay                                  tone start -> note, generated audio
s3-mics capture <seconds> <device>...          both channels of each device; float WAVs into local/audio
s3-mics engine <seconds> <device>...           players on left and right of each device, pitches and levels
s3-mics air <output> <mic> <left|right> [gain] [amplitude] [trials] [output buffer ms]
s3-mics replay [file.wav] [runs]               identical pitches on every run?
A device is an id, or a part of one; a PipeWire sink is named as pipewire:NODE=<sink>.";

type Res = Result<(), Box<dyn std::error::Error>>;

fn main() -> Res {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let r = match a.as_slice() {
        ["devices"] => devices(),
        ["delay"] => delay(),
        ["capture", secs, d @ ..] if !d.is_empty() => capture(secs.parse()?, d),
        ["engine", secs, d @ ..] if !d.is_empty() => engine(secs.parse()?, d),
        ["air", o, m, side, rest @ ..] => air(o, m, side, rest),
        ["replay", rest @ ..] => replay(rest),
        _ => Err(USAGE.into()),
    };
    println!("allocations inside audio callbacks: {}", rt_alloc::violations());
    r
}

fn pick(b: &Backend, name: &str) -> Result<DeviceInfo, String> {
    b.find(name).or_else(|| b.devices().into_iter().find(|d| d.id.contains(name))).ok_or(format!("no device matches {name}"))
}

fn devices() -> Res {
    let t = Instant::now();
    let b = Backend::new()?;
    println!("{} ({:.0} ms to start and enumerate)", b.version(), t.elapsed().as_secs_f64() * 1000.0);
    for d in b.devices() {
        println!(
            "in {:>3}  out {:>3}  {:>6} Hz  low latency in {:>5.1} out {:>5.1} ms  {}{}{}",
            d.max_input_channels,
            d.max_output_channels,
            d.default_sample_rate_hz,
            d.low_input_latency_sec * 1000.0,
            d.low_output_latency_sec * 1000.0,
            d.id,
            if d.is_default_input { "  [default in]" } else { "" },
            if d.is_default_output { "  [default out]" } else { "" }
        );
    }
    Ok(())
}

fn summary(v: &[f64]) -> String {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    if s.is_empty() {
        return "none".into();
    }
    format!("min {:.1}  median {:.1}  mean {:.1}  max {:.1} ms  (n={})", s[0], s[s.len() / 2], s.iter().sum::<f64>() / s.len() as f64, s[s.len() - 1], s.len())
}

fn delay() -> Res {
    println!("Reference test (48 kHz, 480-frame blocks, A4 at sample 48000): {:.1} ms", latency::analysis_delay_ms(48000.0, 480, 0, 440.0).unwrap());
    println!("\nsample time, onset moved across the 33 ms analysis grid in 1 ms steps:");
    for rate in [48000.0, 44100.0] {
        for block in [128, 256, 480, 512, 1024] {
            let v: Vec<f64> = (0..33).filter_map(|ms| latency::analysis_delay_ms(rate, block, (ms as f64 * rate / 1000.0) as usize, 440.0)).collect();
            println!("  {rate} Hz, {block:>4} frames: {}", summary(&v));
        }
    }
    for hz in [110.0, 220.0, 440.0, 880.0] {
        let v: Vec<f64> = (0..33).filter_map(|ms| latency::analysis_delay_ms(48000.0, 480, ms * 48, hz)).collect();
        println!("  48000 Hz,  480 frames, {hz} Hz: {}", summary(&v));
    }
    println!("\nreal time, a device thread and the 33 ms analysis thread:");
    for block in [256, 512, 1024] {
        println!("  48000 Hz, {block:>4} frames: {}", summary(&latency::real_time_delay_ms(48000.0, block, 12, 440.0)));
    }
    Ok(())
}

fn line_report(l: &s3_mics::portaudio::Line) {
    let s = &l.stats;
    println!(
        "{}: {} ch @ {} Hz, {:.1} ms latency reported, {} callbacks, blocks {}-{} frames, {} frames; overflow {} underflow {}; longest callback {:.0} µs",
        l.device(),
        l.channels,
        l.sample_rate_hz,
        l.latency_sec * 1000.0,
        s.callbacks.load(Relaxed),
        s.min_block.load(Relaxed),
        s.max_block.load(Relaxed),
        s.frames.load(Relaxed),
        s.input_overflows.load(Relaxed) + s.output_overflows.load(Relaxed),
        s.input_underflows.load(Relaxed) + s.output_underflows.load(Relaxed),
        s.longest_ns.load(Relaxed) as f64 / 1000.0
    );
}

/// A recording buffer the callback fills without allocating.
struct Recording {
    samples: Vec<std::sync::atomic::AtomicU32>,
    len: AtomicUsize,
}

fn capture(secs: f64, names: &[&str]) -> Res {
    let b = Backend::new()?;
    let mut open = vec![];
    for n in names {
        let d = pick(&b, n)?;
        let t = Instant::now();
        let rec = Arc::new(Recording { samples: (0..((secs + 2.0) * d.default_sample_rate_hz) as usize * 2).map(|_| Default::default()).collect(), len: AtomicUsize::new(0) });
        let r = rec.clone();
        let line = b.open_input(&d.id, 2, Box::new(move |s, _, _, _| {
            let at = r.len.load(Relaxed);
            let n = s.len().min(r.samples.len() - at);
            for (d, s) in r.samples[at..].iter().zip(&s[..n]) {
                d.store(s.to_bits(), Relaxed);
            }
            r.len.store(at + n, std::sync::atomic::Ordering::Release);
        }));
        match line {
            Ok(l) => {
                println!("{}: open after {:.0} ms", d.id, t.elapsed().as_secs_f64() * 1000.0);
                open.push((d, l, rec));
            }
            Err(e) => println!("{}: {e} after {:.0} ms", d.id, t.elapsed().as_secs_f64() * 1000.0),
        }
    }
    thread::sleep(Duration::from_secs_f64(secs));
    for (i, (_, line, rec)) in open.into_iter().enumerate() {
        line_report(&line);
        let ch = line.channels;
        let s: Vec<f32> = rec.samples[..rec.len.load(std::sync::atomic::Ordering::Acquire)].iter().map(|v| f32::from_bits(v.load(Relaxed))).collect();
        let (mut e, mut lr) = ([0f64; 2], 0f64);
        let mut differ = 0usize;
        let mut peak = [0f32; 2];
        for f in s.chunks_exact(ch) {
            for c in 0..ch.min(2) {
                e[c] += (f[c] as f64).powi(2);
                peak[c] = peak[c].max(f[c].abs());
            }
            if ch > 1 {
                lr += f[0] as f64 * f[1] as f64;
                differ += (f[0] != f[1]) as usize;
            }
        }
        let n = (s.len() / ch).max(1) as f64;
        println!(
            "  RMS left {:.6} right {:.6}, peak {:.4} / {:.4}, correlation {:.3}, frames where left and right differ: {:.1} %",
            (e[0] / n).sqrt(),
            (e[1] / n).sqrt(),
            peak[0],
            peak[1],
            lr / (e[0] * e[1]).sqrt().max(1e-12),
            100.0 * differ as f64 / n
        );
        let path = format!("{}/../../local/audio/mic-{i}.wav", env!("CARGO_MANIFEST_DIR"));
        wav::write(Path::new(&path), line.sample_rate_hz as u32, ch as u16, &s)?;
        println!("  {path}");
    }
    Ok(())
}

fn engine(secs: f64, names: &[&str]) -> Res {
    let b = Backend::new()?;
    let mut slots = vec![];
    for n in names {
        let d = pick(&b, n)?;
        for side in [ChannelSide::Left, ChannelSide::Right].into_iter().take(d.max_input_channels) {
            slots.push(MicSlot { player_id: slots.len() as i32 + 1, device: d.id.clone(), side, input_gain: 1.0, threshold: 0.003 });
        }
    }
    let log: Arc<Mutex<Vec<Vec<PitchSample>>>> = Arc::default();
    let l = log.clone();
    let mut e = MicEngine::start(&b, &slots, move |s| l.lock().unwrap().push(s.to_vec()));
    for (d, why) in &e.failed {
        println!("{d}: {why}");
    }
    thread::sleep(Duration::from_secs_f64(secs));
    let lines = std::mem::take(&mut e.lines);
    drop(e);
    lines.iter().for_each(line_report);
    let log = log.lock().unwrap();
    println!("{} analyses in {secs} s", log.len());
    for (i, s) in slots.iter().enumerate() {
        let mine: Vec<_> = log.iter().filter_map(|p| p.iter().find(|x| x.player_id == s.player_id)).collect();
        let voiced: Vec<_> = mine.iter().filter(|x| x.midi_note >= 0.0).map(|x| x.midi_note).collect();
        println!("player {} ({} {:?}): {} analyses, {} voiced, loudest {:.5}, notes {:?}", i + 1, s.device, s.side, mine.len(), voiced.len(), mine.iter().map(|x| x.level).fold(0.0, f64::max), &voiced[..voiced.len().min(20)]);
    }
    Ok(())
}

fn air(output: &str, mic: &str, side: &str, rest: &[&str]) -> Res {
    let b = Backend::new()?;
    let (o, m) = (pick(&b, output)?, pick(&b, mic)?);
    let num = |i: usize, d: f64| rest.get(i).map_or(Ok(d), |v| v.parse());
    let opts = AirOptions {
        output: &o.id,
        input: &m.id,
        side: if side == "right" { ChannelSide::Right } else { ChannelSide::Left },
        input_gain: num(0, 1.0)?,
        amplitude: num(1, 0.1)? as f32,
        trials: num(2, 5.0)? as usize,
        output_latency_sec: num(3, 0.0)? / 1000.0,
    };
    let r = latency::through_the_air(&b, &opts)?;
    println!("{} -> {} ({side})", o.id, m.id);
    println!("heard {} of {} tones, level {:.5} after gain {}", r.trials_ms.len(), opts.trials, r.level, opts.input_gain);
    println!("trigger -> note: {}", summary(&r.trials_ms));
    println!("first sample at the DAC (as the driver reports it) -> note: {}", summary(&r.from_dac_ms));
    println!("reported latency: output {:.1} ms, input {:.1} ms", r.output_latency_ms, r.input_latency_ms);
    Ok(())
}

fn replay(rest: &[&str]) -> Res {
    let (rate, song) = match rest.first() {
        Some(f) => {
            let (rate, ch, s) = wav::read(Path::new(f))?;
            (rate as f64, s.chunks_exact(ch).map(|f| f[0]).collect())
        }
        None => (48000.0, synthetic_singer(48000.0, 60.0)),
    };
    let runs: usize = rest.get(1).map_or(Ok(100), |v| v.parse())?;
    let bits = |v: &[PitchSample]| v.iter().map(PitchSample::bits).collect::<Vec<_>>();
    let t = Instant::now();
    let first = pitch_sequence(&song, rate, 480);
    let each = t.elapsed().as_secs_f64() / first.len() as f64;
    let same = (0..runs).filter(|_| bits(&pitch_sequence(&song, rate, 480)) == bits(&first)).count();
    println!("{:.0} s of audio, {} analyses ({:.2} ms each), {} voiced; identical to the last bit: {same} of {runs} runs", song.len() as f64 / rate, first.len(), each * 1000.0, first.iter().filter(|s| s.midi_note >= 0.0).count());
    for block in [32, 96, 128, 256, 512, 1024] {
        let other = pitch_sequence(&song, rate, block);
        let notes = first.iter().zip(&other).filter(|(a, b)| a.midi_note != b.midi_note).count();
        println!("  in {block}-frame blocks instead of 480: {notes} of {} smoothed notes differ", first.len());
    }
    Ok(())
}
