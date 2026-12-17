//! The editor's re-recording: exactly the frames between two moments end up in the file.

use uk_audio::BlockTime;
use uk_audio::editor::decode;
use uk_audio::mics::Recorder;
use uk_core::players::{
    MicBinding,
    MicChannelSide::{Mono, Right},
};

use crate::support::{FakeBackend, device};

/// Frame n of the right channel is n / 2^17, of the left its negative: every frame can be told from the others.
fn block(from: usize, frames: usize) -> Vec<f32> {
    (from..from + frames).flat_map(|n| [-(n as f32), n as f32]).map(|v| v / 131_072.0).collect()
}

#[test]
fn a_take_is_the_frames_between_its_two_moments() {
    let backend = FakeBackend::new(vec![device("mic", 2, 0, 48000.0)]);
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("take.wav");
    let mut recorder = Recorder::open(&backend, &MicBinding::new("mic", Right)).unwrap();

    // Frame 0 is at the mic at 5 s.
    let mut at = 0;
    let mut push = |frames: usize, backend: &FakeBackend| {
        let at_us = 5e6 + at as f64 / 48000.0 * 1e6;
        backend.push("mic", &block(at, frames), 2, &BlockTime { at_us });
        at += frames;
    };
    push(480, &backend);
    assert!(recorder.level_rms() > 0.0, "a level before anything is recorded");
    assert!(recorder.take_peak() >= recorder.level_rms());

    // From 20 ms to 120 ms after the first frame.
    recorder.record(&path, 5_020_000.0, Some(5_120_000.0)).unwrap();
    for frames in [480, 33, 1000, 480, 4800, 4800] {
        push(frames, &backend);
    }
    let take = recorder.finish().unwrap();

    let (rate, left, right) = {
        let audio = decode(&path).unwrap();
        (audio.rate, audio.channels[0].clone(), audio.channels[1].clone())
    };
    assert_eq!((48000, 4800), (rate, left.len()));
    assert_eq!(left, right, "mono");
    let first = 960;
    assert!(left.iter().enumerate().all(|(i, v)| (v * 131_072.0).round() as usize == first + i), "no gap");
    assert_eq!((4800, 0), (take.frames, take.dropped_frames));
    assert!((take.started_at_us - 5_020_000.0).abs() < 0.01);
    assert_eq!(48000, take.sample_rate_hz);

    // And another one, stopped by hand.
    recorder.record(&path, 0.0, None).unwrap();
    push(1000, &backend);
    assert_eq!(1000, recorder.finish().unwrap().frames);
}

#[test]
fn mono_takes_both_channels_and_a_cancelled_take_leaves_no_file() {
    let backend = FakeBackend::new(vec![device("mic", 2, 0, 44100.0)]);
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("take.wav");
    let mut recorder = Recorder::open(&backend, &MicBinding::new("mic", Mono)).unwrap();
    recorder.record(&path, 0.0, None).unwrap();
    backend.push("mic", &[0.2, 0.4, 0.2, 0.4], 2, &BlockTime::default());
    recorder.finish().unwrap();
    assert!((decode(&path).unwrap().channels[0][1] - 0.3).abs() < 1e-6);

    recorder.record(&path, 0.0, None).unwrap();
    recorder.cancel();
    assert!(!path.exists());
    assert!(recorder.finish().is_err(), "nothing is being recorded");
}

#[test]
fn a_missing_mic_is_an_error() {
    let backend = FakeBackend::new(vec![device("speaker", 0, 2, 48000.0)]);
    assert!(Recorder::open(&backend, &MicBinding::new("mic", Mono)).is_err());
    assert!(Recorder::open(&backend, &MicBinding::new("speaker", Mono)).is_err());
}
