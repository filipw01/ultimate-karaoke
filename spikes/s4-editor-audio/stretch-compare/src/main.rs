//! Every candidate on the same signals: does an onset on a beat stay on the beat, does the pitch stay, what does it
//! cost. With a WAV (16-bit or float, stereo) as argument also on real music, and the results written for listening.
mod engines;
mod pinned;
use engines::{NAMES, Stereo, run};
use std::f64::consts::TAU;
use std::path::Path;

const RATE: u32 = 48000;
const R: f64 = RATE as f64;
const SPEEDS: [f64; 4] = [0.5, 0.7, 0.85, 0.95];

fn main() {
    let music = std::env::args().nth(1).map(|p| (p.clone(), read_wav(Path::new(&p))));
    // Beats at 117.3 BPM: they fall on no round sample number.
    let beats: Vec<i64> = (1..38).map(|b| (b as f64 * 60.0 / 117.3 * R).round() as i64).collect();
    let mut bursts: Stereo = [vec![0.0; RATE as usize * 20], vec![0.0; RATE as usize * 20]];
    let mut rng = 1u64;
    for b in &beats {
        for i in 0..4800 {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let v = ((rng >> 33) as f32 / (1u64 << 31) as f32 * 2.0 - 1.0) * 0.5 * (-(i as f32) / 1200.0).exp();
            for c in &mut bursts {
                c[*b as usize + i] = v;
            }
        }
    }
    let voice = |f: &[f64]| -> Stereo {
        let v: Vec<f32> = (0..RATE as usize * 6).map(|i| f.iter().flat_map(|f| (1..=5).map(move |h| 0.3 / h as f64 * (TAU * f * h as f64 * i as f64 / R).sin())).sum::<f64>() as f32).collect();
        [v.clone(), v]
    };

    println!("tones: 110, 220, 880 Hz voices and a three-note chord, five harmonics each\nonset = first sample over 25 % of the burst's peak, minus the mapped beat; pre-echo = energy in the 60 ms before against the 60 ms after");
    println!("{:<24}{:>6}{:>26}{:>12}{:>26}{:>36}{:>10}{:>12}", "", "speed", "onset min/med/max ms", "pre-echo", "pitch error, cents", "SNR med (worst 10 %), dB", "ms per s", "worst block");
    for name in NAMES {
        for speed in SPEEDS {
            let r = run(name, &bursts, RATE, speed, &beats);
            let mut on = vec![];
            let mut pre = vec![];
            for b in &beats {
                let o = (*b as f64 / speed).round() as usize;
                let from = o.saturating_sub(4800);
                let peak = bursts[0][*b as usize..*b as usize + 2400].iter().fold(0f32, |a, v| a.max(v.abs()));
                if o + 4800 > r.out[0].len() { continue; }
                if let Some(i) = r.out[0][from..o + 4800].iter().position(|v| v.abs() > 0.25 * peak) {
                    on.push((from + i) as f64 - o as f64);
                }
                let e = |s: &[f32]| s.iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
                pre.push(10.0 * (e(&r.out[0][o - 2880..o]) / e(&r.out[0][o..o + 2880])).max(1e-12).log10());
            }
            on.sort_by(f64::total_cmp);
            pre.sort_by(f64::total_cmp);
            // Steady tones have no onset on the beats, but a chart does not know that: pinned all the same.
            let q: Vec<_> = [&[110.3][..], &[220.7], &[881.9], &[220.7, 278.1, 330.9]].iter().map(|f| tone_quality(&run(name, &voice(f), RATE, speed, &beats).out[0], f)).collect();
            let ms = |v: f64| v / R * 1000.0;
            println!(
                "{name:<24}{speed:>6}{:>26}{:>12}{:>26}{:>36}{:>10.1}{:>12}",
                format!("{:.2} / {:.2} / {:.2}", ms(on[0]), ms(on[on.len() / 2]), ms(on[on.len() - 1])),
                format!("{:.0} dB", pre[pre.len() / 2]),
                q.iter().map(|q| format!("{:+.1}", q.0)).collect::<Vec<_>>().join(" / "),
                q.iter().map(|q| format!("{:.0} ({:.0})", q.1, q.2)).collect::<Vec<_>>().join(" "),
                r.total_ms / 20.0,
                r.worst_ms.map_or("-".into(), |w| format!("{w:.2} ms")),
            );
        }
    }

    let Some((path, song)) = music else { return };
    println!("\nmusic: {path}\nlag = where 20 ms of the output around a beat match the source best, minus where they should (±30 ms)");
    let pins: Vec<i64> = beats.iter().map(|b| b + 5 * RATE as i64).filter(|b| *b < song[0].len() as i64 - 9600).collect();
    for name in NAMES {
        for speed in [0.5, 0.75] {
            let r = run(name, &song, RATE, speed, &pins);
            let mut lags = vec![];
            for p in &pins {
                let o = (*p as f64 / speed).round() as i64;
                let g = &r.out[0][(o - 480) as usize..(o + 480) as usize];
                let best = (-1440i64..=1440).map(|l| {
                    let s = &song[0][(p - 480 - l) as usize..(p + 480 - l) as usize];
                    let (mut d, mut e) = (0f64, 0f64);
                    for (a, b) in g.iter().zip(s) { d += (a * b) as f64; e += (b * b) as f64; }
                    (d / e.max(1e-9).sqrt(), l)
                }).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
                lags.push(best.1 as f64 / R * 1000.0);
            }
            let exact = lags.iter().filter(|l| **l == 0.0).count();
            let near = lags.iter().filter(|l| l.abs() < 1.0).count();
            let mut a: Vec<f64> = lags.iter().map(|l| l.abs()).collect();
            a.sort_by(f64::total_cmp);
            println!("{name:<24}{speed:>6}  exact {exact:>2}, within 1 ms {near:>2} of {}; median |lag| {:.2} ms, 90 % {:.2} ms", lags.len(), a[a.len() / 2], a[a.len() * 9 / 10]);
            let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../local/audio/listen");
            std::fs::create_dir_all(&dir).unwrap();
            write_wav(&dir.join(format!("{}-{speed}.wav", name.replace([' ', ','], "-").replace("--", "-"))), &r.out);
        }
    }
}

/// Over 100 ms pieces: median pitch error in cents; signal-to-rest in dB, median and worst tenth. The pitch is fitted in
/// each piece, so a slow phase movement is not counted as noise.
fn tone_quality(out: &[f32], f: &[f64]) -> (f64, f64, f64) {
    let (mut cents, mut snr) = (vec![], vec![]);
    for w in out[RATE as usize..5 * RATE as usize].chunks_exact(4800) {
        let total = w.iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
        let rest = |c: f64| {
            let mut r: Vec<f64> = w.iter().map(|v| *v as f64).collect();
            // The partials are not orthogonal in a short piece: take them out one by one, twice.
            for _ in 0..2 {
                for f in f.iter().flat_map(|f| (1..=5).map(move |h| f * h as f64 * 2f64.powf(c / 1200.0))) {
                    remove(&mut r, f);
                }
            }
            r.iter().map(|v| v * v).sum::<f64>()
        };
        let (mut lo, mut hi) = (-40.0, 40.0);
        let start = (-8..=8).map(|i| i as f64 * 5.0).min_by(|a, b| rest(*a).total_cmp(&rest(*b))).unwrap();
        (lo, hi) = (f64::max(lo, start - 5.0), f64::min(hi, start + 5.0));
        for _ in 0..12 {
            let (a, b) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
            if rest(a) > rest(b) { lo = a } else { hi = b }
        }
        let c = (lo + hi) / 2.0;
        cents.push(c);
        snr.push(10.0 * (total / rest(c).max(total * 1e-9)).log10());
    }
    cents.sort_by(f64::total_cmp);
    snr.sort_by(f64::total_cmp);
    (cents[cents.len() / 2], snr[snr.len() / 2], snr[snr.len() / 10])
}

/// Subtracts the sine and cosine at `f` that fit best.
fn remove(s: &mut [f64], f: f64) {
    let w = TAU * f / R;
    let (dc, ds) = (w.cos(), w.sin());
    let (mut x, mut y, mut c, mut q) = (1f64, 0f64, 0f64, 0f64);
    for v in s.iter() {
        c += v * x;
        q += v * y;
        (x, y) = (x * dc - y * ds, x * ds + y * dc);
    }
    let k = 2.0 / s.len() as f64;
    (x, y) = (1.0, 0.0);
    for v in s.iter_mut() {
        *v -= k * (c * x + q * y);
        (x, y) = (x * dc - y * ds, x * ds + y * dc);
    }
}

fn read_wav(p: &Path) -> Stereo {
    let b = std::fs::read(p).unwrap();
    let data = b.windows(4).position(|w| w == b"data").unwrap() + 8;
    assert_eq!(&b[22..24], &[2, 0], "stereo");
    assert_eq!(&b[24..28], RATE.to_le_bytes(), "48 kHz");
    let v: Vec<f32> = if b[34] == 16 { b[data..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect() } else { b[data..].chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect() };
    [v.iter().step_by(2).copied().collect(), v.iter().skip(1).step_by(2).copied().collect()]
}

fn write_wav(p: &Path, s: &Stereo) {
    let n = (s[0].len() * 4) as u32;
    let mut v = vec![];
    v.extend(b"RIFF"); v.extend((36 + n).to_le_bytes()); v.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0"); v.extend(RATE.to_le_bytes()); v.extend((RATE * 4).to_le_bytes()); v.extend(b"\x04\0\x10\0data"); v.extend(n.to_le_bytes());
    for (l, r) in s[0].iter().zip(&s[1]) { for x in [l, r] { v.extend(((x.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()); } }
    std::fs::write(p, v).unwrap();
}
