use std::f64::consts::TAU;
use std::path::Path;
use std::process::Command;

use uk_audio::editor::{StereoAudio, decode, decode_at, length_sec};
use uk_audio::wav::WavWriter;

const RATE: u32 = 44100;

/// Two seconds of two tones with one loud burst, whose place is easy to find.
fn source() -> StereoAudio {
    let burst_at = 60_000;
    let channel = |hz: f64| {
        (0..2 * RATE as usize)
            .map(|i| {
                let t = i as f64 / f64::from(RATE);
                let since = i as f64 - f64::from(burst_at);
                let burst = if since >= 0.0 { 0.6 * (-since / 300.0).exp() * (TAU * 3000.0 * t).sin() } else { 0.0 };
                (0.1 * (TAU * hz * t).sin() + burst) as f32
            })
            .collect()
    };
    StereoAudio { rate: RATE, channels: [channel(220.0), channel(330.0)] }
}

fn write_wav(path: &Path, audio: &StereoAudio) {
    let mut wav = WavWriter::create(path, audio.rate, 2).unwrap();
    let interleaved: Vec<f32> = audio.channels[0].iter().zip(&audio.channels[1]).flat_map(|(l, r)| [*l, *r]).collect();
    wav.write(&interleaved).unwrap();
    wav.finish().unwrap();
}

/// How many samples later `decoded` has what `source` has, by the best fit around the burst.
fn shift(source: &[f32], decoded: &[f32]) -> i64 {
    let distance = |lag: i64| -> f32 {
        (59_000i64..62_000).map(|i| (source[i as usize] - decoded.get((i + lag) as usize).copied().unwrap_or(0.0)).powi(2)).sum()
    };
    (-3000..=3000).min_by(|a, b| distance(*a).total_cmp(&distance(*b))).unwrap()
}

#[test]
fn a_wav_comes_back_bit_for_bit() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("a.wav");
    let audio = source();
    write_wav(&path, &audio);
    let back = decode(&path).unwrap();
    assert_eq!(audio.rate, back.rate);
    assert_eq!(audio.channels, back.channels);
}

#[test]
fn another_rate_keeps_the_place() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("a.wav");
    write_wav(&path, &source());
    let back = decode_at(&path, 48000).unwrap();
    assert_eq!((48000, 96000), (back.rate, back.frames()));
    let there_and_back = uk_audio::editor::resample(&back.channels[0], 48000, RATE);
    assert_eq!(0, shift(&source().channels[0], &there_and_back));
}

/// Files are made on the spot with ffmpeg; without it this passes trivially.
#[test]
fn every_format_decodes_at_its_place() {
    let folder = tempfile::tempdir().unwrap();
    let wav = folder.path().join("source.wav");
    let audio = source();
    write_wav(&wav, &audio);
    for (name, options) in [
        ("a.mp3", &["-c:a", "libmp3lame", "-b:a", "192k"][..]),
        ("a.flac", &["-c:a", "flac"]),
        ("a.ogg", &["-c:a", "libvorbis", "-q:a", "6"]),
        ("a.m4a", &["-c:a", "aac", "-b:a", "192k"]),
        ("pcm16.wav", &["-c:a", "pcm_s16le"]),
        ("pcm24.wav", &["-c:a", "pcm_s24le"]),
        ("mono.wav", &["-ac", "1", "-c:a", "pcm_s16le"]),
    ] {
        let path = folder.path().join(name);
        let made = Command::new("ffmpeg").args(["-v", "error", "-y", "-i"]).arg(&wav).args(options).arg(&path).output();
        if !made.is_ok_and(|o| o.status.success()) {
            eprintln!("skipped: ffmpeg cannot make {name}");
            continue;
        }
        let back = decode(&path).unwrap();
        assert_eq!(RATE, back.rate, "{name}");
        if name == "mono.wav" {
            assert_eq!(back.channels[0], back.channels[1], "mono is heard on both sides");
        } else {
            assert_eq!(0, shift(&audio.channels[0], &back.channels[0]), "{name} is shifted");
            assert_eq!(0, shift(&audio.channels[1], &back.channels[1]), "{name} is shifted");
        }
        let longer = back.frames() as i64 - audio.frames() as i64;
        assert!((0..=2048).contains(&longer), "{name}: {longer} frames longer");
    }
}

#[test]
fn what_is_no_audio_is_an_error() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("a.mp3");
    assert!(decode(&path).is_err());
    std::fs::write(&path, "#TITLE:not a sound").unwrap();
    assert!(decode(&path).unwrap_err().contains("a.mp3"));
}

#[test]
fn the_length_is_that_of_the_decoded_sound() {
    let folder = tempfile::tempdir().unwrap();
    let wav = folder.path().join("a.wav");
    write_wav(&wav, &source());
    assert_eq!(Ok(2.0), length_sec(&wav));
    for name in ["a.mp3", "a.m4a", "a.flac", "a.ogg"] {
        let path = folder.path().join(name);
        let Ok(made) = Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(&wav).arg(&path).status() else { return };
        if !made.success() {
            continue;
        }
        let decoded = decode(&path).unwrap();
        let decoded_sec = decoded.frames() as f64 / f64::from(decoded.rate);
        let sec = length_sec(&path).unwrap();
        assert!((sec - decoded_sec).abs() < 0.06, "{name}: {sec} and {decoded_sec}");
    }
    std::fs::write(&wav, "no sound").unwrap();
    assert!(length_sec(&wav).is_err());
}
