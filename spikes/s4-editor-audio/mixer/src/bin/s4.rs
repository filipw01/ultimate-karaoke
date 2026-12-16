use editor_audio::chart::Chart;
use editor_audio::engine::{EditorAudio, device_rate, force_short_cycle};
use editor_audio::mixer::{Command, Mixer, Plan};
use editor_audio::song::{Song, Stem, decode};
use s3_mics::portaudio::Backend;
use s3_mics::rt_alloc::{self, RtAlloc};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

#[global_allocator]
static ALLOC: RtAlloc = RtAlloc;

const USAGE: &str = "s4 render <song folder> <out.wav> [speed] [from s] [seconds]   vocals, instrumental, note tones, metronome
s4 prove <song folder>                  every note of the chart: does its tone start where the song has it?
s4 align <audio> <ffmpeg.f32>           is our decoding shifted against ffmpeg's? (ffmpeg -i … -f f32le -ac 2 …)
s4 play <device> <song folder> [speed] [seconds] [loudness] [buffer ms]
A song folder holds one .txt, '… [VOC].mp3' and '… [INSTR].mp3'.";

type Res = Result<(), Box<dyn std::error::Error>>;

fn main() -> Res {
    force_short_cycle();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let num = |i: usize, d: f64| a.get(i).map_or(Ok(d), |v| v.parse::<f64>());
    match a.as_slice() {
        ["render", dir, out, ..] => render(Path::new(dir), Path::new(out), num(3, 1.0)?, num(4, 0.0)?, num(5, 30.0)?),
        ["prove", dir] => prove(Path::new(dir)),
        ["align", file, raw] => align(Path::new(file), Path::new(raw)),
        ["play", device, dir, ..] => play(device, Path::new(dir), num(3, 1.0)?, num(4, 5.0)?, num(5, 0.1)? as f32, num(6, 50.0)? / 1000.0),
        _ => Err(USAGE.into()),
    }
}

fn open(dir: &Path, rate: u32) -> Result<(Arc<Song>, Chart), Box<dyn std::error::Error>> {
    let files: Vec<PathBuf> = std::fs::read_dir(dir)?.map(|f| f.map(|f| f.path())).collect::<Result<_, _>>()?;
    let find = |end: &str| files.iter().find(|f| f.to_string_lossy().ends_with(end)).ok_or(format!("no …{end} in the folder"));
    let t = Instant::now();
    let song = Song::load(&[find("[VOC].mp3")?, find("[INSTR].mp3")?], rate)?;
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    let bytes: usize = song.stems.iter().map(|s| s.mono.len() * 12).sum();
    println!("{:.0} s of song, {} stems at {rate} Hz, decoded in {ms:.0} ms, {} MB in memory", song.frames() as f64 / rate as f64, song.stems.len(), bytes / 1_000_000);
    Ok((Arc::new(song), Chart::read(find(".txt")?)?))
}

fn render(dir: &Path, out: &Path, speed: f64, from: f64, seconds: f64) -> Res {
    let (song, chart) = open(dir, 48000)?;
    let (mut m, mut r) = Mixer::new(song.clone());
    r.send(Command::Plan(Arc::new(Plan::of_chart(&chart, &song, true, true))));
    r.send(Command::Speed(speed));
    r.send(Command::Seek((from * 48000.0) as i64));
    r.send(Command::Master(0.6));
    r.send(Command::Play);
    let mut v = vec![0f32; (seconds * 48000.0) as usize * 2];
    let t = Instant::now();
    v.chunks_mut(1024).for_each(|b| m.render(b, 2));
    println!("{seconds} s rendered in {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
    s3_mics::wav::write(out, 48000, 2, &v)?;
    println!("{}", out.display());
    Ok(())
}

/// Left channel of a render of the whole song with only some of it audible; the schedule is the same each time.
fn solo(song: &Arc<Song>, plan: &Arc<Plan>, speed: f64, stems: f32, tones: f32) -> Vec<f32> {
    let (mut m, mut r) = Mixer::new(song.clone());
    for c in [Command::Plan(plan.clone()), Command::StemGain(0, stems), Command::StemGain(1, stems), Command::ToneGain(tones), Command::Speed(speed), Command::Play] {
        r.send(c);
    }
    let mut v = vec![0f32; (song.frames() as f64 / speed) as usize * 2];
    v.chunks_mut(1024).for_each(|b| m.render(b, 2));
    v.into_iter().step_by(2).collect()
}

fn prove(dir: &Path) -> Res {
    let (song, chart) = open(dir, 48000)?;
    let plan = Arc::new(Plan::of_chart(&chart, &song, true, false));
    let left: Vec<f32> = (0..song.frames() as usize).map(|i| song.stems.iter().map(|s| s.channels[0].get(i).copied().unwrap_or(0.0)).sum()).collect();
    println!("{} notes", plan.tones.len());
    for speed in [1.0, 0.9, 0.8, 0.7, 0.6, 0.5] {
        let audio = solo(&song, &plan, speed, 1.0, 0.0);
        let tones = solo(&song, &plan, speed, 0.0, 0.3);
        let (mut tone_ok, mut after_silence, mut same, mut best_here, mut compared, mut worst) = (0, 0, 0, 0, 0, 0f32);
        let mut last_end = i64::MIN;
        for t in &plan.tones {
            let o = (t.start as f64 / speed).round() as i64;
            // The tone's first sample is visible when the note before has died away.
            if t.start > last_end + 10 {
                after_silence += 1;
                tone_ok += (tones[o as usize] != 0.0 && tones[o as usize - 8..o as usize].iter().all(|s| *s == 0.0)) as usize;
            }
            last_end = last_end.max(t.end);
            let error = (audio[o as usize] - left[t.start as usize]).abs();
            same += (error < 1e-4) as usize;
            worst = worst.max(error);
            let window = |v: &[f32], at: i64| v[(at - 120) as usize..(at + 120) as usize].to_vec();
            let here = window(&audio, o);
            if here.iter().map(|s| s * s).sum::<f32>() > 0.01 {
                compared += 1;
                let distance = |lag: i64| here.iter().zip(window(&left, t.start + lag)).map(|(a, b)| (a - b).powi(2)).sum::<f32>();
                best_here += ((-480..=480).min_by(|a, b| distance(*a).total_cmp(&distance(*b))) == Some(0)) as usize;
            }
        }
        println!("speed {speed}: tone starts on the beat's sample {tone_ok}/{after_silence}; song at that sample is the original {same}/{} (largest difference {worst:.1e}); 5 ms around it fit best unshifted {best_here}/{compared}", plan.tones.len());
    }
    Ok(())
}

fn align(file: &Path, raw: &Path) -> Res {
    let (rate, ours) = decode(file)?;
    let theirs: Vec<f32> = std::fs::read(raw)?.chunks_exact(8).map(|c| f32::from_le_bytes(c[..4].try_into().unwrap())).collect();
    let ours = Stem::new(ours);
    println!("{rate} Hz; ours {} frames, ffmpeg {}", ours.mono.len(), theirs.len());
    let at = ours.mono.len() / 3;
    let (w, n) = (&ours.channels[0][at..at + 20000], 20000);
    let distance = |lag: i64| w.iter().zip(&theirs[(at as i64 + lag) as usize..][..n]).map(|(a, b)| (a - b).powi(2)).sum::<f32>();
    let lag = (-3000..=3000).min_by(|a, b| distance(*a).total_cmp(&distance(*b))).unwrap();
    println!("same audio at a shift of {lag} samples, rest {:.1e}", (distance(lag) / n as f32).sqrt());
    Ok(())
}

fn play(device: &str, dir: &Path, speed: f64, seconds: f64, loudness: f32, buffer_sec: f64) -> Res {
    let b = Backend::new()?;
    let (song, chart) = open(dir, device_rate(&b, device)?)?;
    let plan = Arc::new(Plan::of_chart(&chart, &song, true, true));
    let mut e = EditorAudio::open(&b, device, song, buffer_sec, 0)?;
    for c in [Command::Plan(plan), Command::Master(loudness.min(1.0)), Command::Speed(speed), Command::Seek((chart.gap_ms * e.line.sample_rate_hz / 1000.0) as i64), Command::Play] {
        e.remote.send(c);
    }
    std::thread::sleep(Duration::from_secs_f64(seconds));
    e.remote.send(Command::Pause);
    std::thread::sleep(Duration::from_millis(100));
    let s = &e.line.stats;
    println!("buffer {:.0} ms; {} callbacks, longest {:.2} ms of {:.1} ms; underflows {}; allocations {}; panicked {}", e.line.latency_sec * 1000.0, s.callbacks.load(Relaxed), s.longest_ns.load(Relaxed) as f64 / 1e6, s.max_block.load(Relaxed) as f64 / e.line.sample_rate_hz * 1000.0, s.output_underflows.load(Relaxed), rt_alloc::violations(), s.panicked.load(Relaxed));
    Ok(())
}
