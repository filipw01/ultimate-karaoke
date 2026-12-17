//! Records from microphones for a few seconds and says how each stream ran. Nothing is kept, nothing sounds.
//! `mic_ways <seconds> <device id or pipewire:NODE=source>…`; without ids it lists the microphones and how each can be had.
//! The numbers in `PORTING.md` ("A microphone in use") are from it.

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use uk_audio::AudioBackend;
use uk_audio::clock::now_us;
use uk_audio::mics::offered_inputs;
use uk_audio::port_audio::{PortAudioBackend, use_short_pipewire_cycle};

#[derive(Default)]
struct Heard {
    ages_ms: Vec<f64>,
    blocks: Vec<usize>,
    arrivals_us: Vec<f64>,
    sums: [f64; 5],
    differ: u64,
    frames: u64,
    zeros: u64,
    longest_zeros: u64,
}

fn main() {
    // SAFETY: there is no other thread yet.
    unsafe { use_short_pipewire_cycle() };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seconds: f64 = args.first().map_or(0.0, |s| s.parse().expect("seconds"));
    let backend = PortAudioBackend::new().expect("PortAudio");
    for d in offered_inputs(&backend.devices()) {
        println!("{}: {} ch, {:?}", d.id, d.max_input_channels, backend.input_access(&d.id));
    }
    if args.len() < 2 {
        return;
    }
    let mut open = vec![];
    for id in &args[1..] {
        let heard = Arc::new(Mutex::new(Heard {
            ages_ms: Vec::with_capacity(1 << 17),
            blocks: Vec::with_capacity(1 << 17),
            arrivals_us: Vec::with_capacity(1 << 17),
            ..Heard::default()
        }));
        let to = heard.clone();
        let started = now_us();
        let rate = backend.find(id).map_or(48000.0, |d| d.default_sample_rate_hz);
        let line = backend.open_input(
            id,
            2,
            Box::new(move |samples, frames, channels, time| {
                let mut h = to.lock().unwrap();
                let now = now_us();
                // Age of the newest sample.
                h.ages_ms.push((now - time.at_us) / 1e3 - frames as f64 / rate * 1e3);
                h.blocks.push(frames);
                h.arrivals_us.push(now);
                for f in samples.chunks(channels) {
                    let (l, r) = (f64::from(f[0]), f64::from(f[channels - 1]));
                    for (sum, x) in h.sums.iter_mut().zip([l, r, l * l, r * r, l * r]) {
                        *sum += x;
                    }
                    h.differ += u64::from(f[0] != f[channels - 1]);
                    h.frames += 1;
                    if l == 0.0 && r == 0.0 {
                        h.zeros += 1;
                        h.longest_zeros = h.longest_zeros.max(h.zeros);
                    } else {
                        h.zeros = 0;
                    }
                }
            }),
        );
        match line {
            Ok(line) => open.push((id, line, heard, (now_us() - started) / 1e3)),
            Err(e) => println!("{id}: {e}"),
        }
    }
    thread::sleep(Duration::from_secs_f64(seconds / 2.0));
    if let Ok(links) = std::process::Command::new("pw-link").arg("-l").output() {
        println!("{}", String::from_utf8_lossy(&links.stdout));
    }
    thread::sleep(Duration::from_secs_f64(seconds / 2.0));
    for (id, line, heard, open_ms) in open {
        let (stats, active, latency) = (line.stats(), line.is_active(), line.latency_sec() * 1e3);
        let rate = line.sample_rate_hz();
        let mut h = std::mem::take(&mut *heard.lock().unwrap());
        println!(
            "== {id}\n   open after {open_ms:.0} ms, {rate} Hz, says {latency:.1} ms, {:?}, active {active}, speed {:?}",
            backend.input_access(id),
            stats.speed(rate)
        );
        println!("   {stats:?}");
        if h.frames == 0 {
            continue;
        }
        let gaps: Vec<f64> = h.arrivals_us.windows(2).map(|w| (w[1] - w[0]) / 1e3).collect();
        println!("   longest wait between callbacks {:.1} ms", gaps.iter().copied().fold(0.0, f64::max));
        h.ages_ms.sort_by(f64::total_cmp);
        h.blocks.sort_unstable();
        let at = |q: f64| h.ages_ms[((h.ages_ms.len() - 1) as f64 * q) as usize];
        println!(
            "   newest sample is old: min {:.1}, median {:.1}, p95 {:.1}, max {:.1} ms; blocks {}..{}..{}",
            at(0.0),
            at(0.5),
            at(0.95),
            at(1.0),
            h.blocks[0],
            h.blocks[h.blocks.len() / 2],
            h.blocks[h.blocks.len() - 1]
        );
        let n = h.frames as f64;
        let [l, r, ll, rr, lr] = h.sums;
        let (vl, vr) = (ll / n - (l / n).powi(2), rr / n - (r / n).powi(2));
        println!(
            "   L {:.6} R {:.6} correlation {:.3}, differ in {:.1} %, longest run of zeros {}",
            vl.sqrt(),
            vr.sqrt(),
            (lr / n - l / n * r / n) / (vl * vr).sqrt(),
            100.0 * h.differ as f64 / n,
            h.longest_zeros
        );
    }
}
