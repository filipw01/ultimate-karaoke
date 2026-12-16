//! Stems decoded into memory, all at one rate.
use std::f64::consts::PI;
use std::fs::File;
use std::path::Path;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error;
use symphonia::core::formats::{FormatOptions, TrackType, probe::Hint};
use symphonia::core::io::MediaSourceStream;

pub struct Stem {
    pub channels: [Vec<f32>; 2],
    /// Both channels averaged: what the stretcher compares.
    pub mono: Vec<f32>,
}

impl Stem {
    pub fn new(channels: [Vec<f32>; 2]) -> Self {
        let mono = channels[0].iter().zip(&channels[1]).map(|(l, r)| 0.5 * (l + r)).collect();
        Stem { channels, mono }
    }
}

pub struct Song {
    pub rate: u32,
    pub stems: Vec<Stem>,
}

impl Song {
    pub fn frames(&self) -> i64 {
        self.stems.iter().map(|s| s.mono.len()).max().unwrap_or(0) as i64
    }

    pub fn load(paths: &[&Path], rate: u32) -> Result<Song, String> {
        let stems = paths.iter().map(|p| {
            let (r, c) = decode(p).map_err(|e| format!("{}: {e}", p.display()))?;
            Ok(Stem::new(if r == rate { c } else { c.map(|c| resample(&c, r, rate)) }))
        });
        Ok(Song { rate, stems: stems.collect::<Result<_, String>>()? })
    }
}

/// (rate, left and right); mono becomes both.
pub fn decode(path: &Path) -> Result<(u32, [Vec<f32>; 2]), String> {
    let e = |e: Error| e.to_string();
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mut hint = Hint::new();
    if let Some(x) = path.extension().and_then(|x| x.to_str()) {
        hint.with_extension(x);
    }
    let mut format = symphonia::default::get_probe().probe(&hint, MediaSourceStream::new(Box::new(file), Default::default()), FormatOptions::default(), Default::default()).map_err(e)?;
    let track = format.default_track(TrackType::Audio).ok_or("no audio track")?;
    let id = track.id;
    let params = track.codec_params.as_ref().and_then(|p| p.audio()).ok_or("no audio parameters")?;
    let mut decoder = symphonia::default::get_codecs().make_audio_decoder(params, &AudioDecoderOptions::default()).map_err(e)?;
    let (mut rate, mut out, mut block) = (0, [vec![], vec![]], Vec::<f32>::new());
    while let Some(packet) = format.next_packet().map_err(e)? {
        if packet.track_id != id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(buf) => {
                rate = buf.spec().rate();
                let n = buf.spec().channels().count();
                block.resize(buf.samples_interleaved(), 0.0);
                buf.copy_to_slice_interleaved(&mut block);
                for f in block.chunks_exact(n) {
                    out[0].push(f[0]);
                    out[1].push(f[1.min(n - 1)]);
                }
            }
            // A damaged packet is skipped, as players do.
            Err(Error::DecodeError(_) | Error::IoError(_)) => {}
            Err(x) => return Err(e(x)),
        }
    }
    if rate == 0 { Err("no audio in the file".into()) } else { Ok((rate, out)) }
}

/// Windowed sinc, one filter per phase; sample 0 stays sample 0.
pub fn resample(x: &[f32], from: u32, to: u32) -> Vec<f32> {
    const HALF: i64 = 32;
    let gcd = |mut a: u32, mut b: u32| { while b > 0 { (a, b) = (b, a % b) } a };
    let g = gcd(from, to);
    let (up, down) = ((to / g) as i64, (from / g) as i64);
    let cut = (to as f64 / from as f64).min(1.0) * 0.97;
    let filters: Vec<Vec<f32>> = (0..up).map(|p| {
        let frac = p as f64 / up as f64;
        (1 - HALF..=HALF).map(|k| {
            let t = k as f64 - frac;
            let sinc = if t == 0.0 { 1.0 } else { (PI * cut * t).sin() / (PI * cut * t) };
            (cut * sinc * (0.5 + 0.5 * (PI * t / (HALF as f64 + 1.0)).cos())) as f32
        }).collect()
    }).collect();
    (0..x.len() as i64 * up / down).map(|n| {
        let at = n * down;
        let i = at / up;
        filters[(at % up) as usize].iter().zip(i + 1 - HALF..).map(|(f, k)| if k < 0 { 0.0 } else { f * x.get(k as usize).copied().unwrap_or(0.0) }).sum()
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resampling_keeps_time_and_level() {
        let tone = |rate: f64, n: usize| (0..n).map(|i| (2.0 * PI * 997.0 * i as f64 / rate).sin() as f32).collect::<Vec<_>>();
        let y = resample(&tone(44100.0, 44100), 44100, 48000);
        assert_eq!(48000, y.len());
        let worst = y.iter().zip(tone(48000.0, 48000)).skip(100).take(47800).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        assert!(worst < 1e-3, "{worst}");
    }
}
