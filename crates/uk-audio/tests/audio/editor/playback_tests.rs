//! What the page is told about the position: when it is heard, and when the last jump was.

use std::sync::Arc;

use uk_audio::BlockTime;
use uk_audio::editor::{Command, EditorPlayback, Song, Stem};

use crate::support::{FakeBackend, device};

const RATE: f64 = 48000.0;

struct Player {
    backend: Arc<FakeBackend>,
    playback: EditorPlayback,
    blocks: usize,
}

impl Player {
    fn new() -> Self {
        let backend = Arc::new(FakeBackend::new(vec![device("out", 0, 2, RATE)]));
        let silence = vec![0f32; 48000 * 20];
        let song = Arc::new(Song::new(48000, vec![Stem::new([silence.clone(), silence])]));
        let playback = EditorPlayback::open(&*backend, "out", 0, song).unwrap();
        Self { backend, playback, blocks: 0 }
    }

    /// A callback of 512 frames, heard from 1 s + its place on.
    fn block(&mut self) -> f64 {
        let at_us = 1e6 + (self.blocks * 512) as f64 / RATE * 1e6;
        self.blocks += 1;
        let mut out = [0f32; 1024];
        self.backend.output.lock().unwrap().as_mut().unwrap()(&mut out, 512, 2, &BlockTime { at_us });
        at_us
    }
}

#[test]
fn opens_with_the_editors_buffer() {
    let p = Player::new();
    assert_eq!(0.05, p.backend.output_options.lock().unwrap().unwrap().min_latency_sec);
}

#[test]
fn a_position_comes_with_the_moment_it_is_heard() {
    let mut p = Player::new();
    assert_eq!(None, p.playback.position());
    p.playback.send(Command::Play);
    let started = p.block();
    for _ in 0..40 {
        let at_us = p.block();
        let now = p.playback.position().unwrap();
        assert!((now.at_us - at_us).abs() < 0.01);
        assert!((now.position_sec - (at_us - started) / 1e6).abs() < 1e-6);
        assert_eq!((1.0, started), (now.speed, now.jump_at_us));
    }
}

#[test]
fn a_jump_keeps_its_own_moment() {
    let mut p = Player::new();
    p.playback.send(Command::Play);
    (0..20).for_each(|_| {
        p.block();
    });
    let before = p.playback.position().unwrap();
    p.playback.send(Command::Seek(10 * 48000));
    let jumped = p.block();
    // Blocks come in pairs: a reader that missed the one that jumped still learns when it was.
    p.block();
    let after = p.playback.position().unwrap();
    assert_eq!(before.jump + 1, after.jump);
    assert!((after.jump_at_us - jumped).abs() < 0.01);
    assert!((after.position_sec - 10.0 - 512.0 / RATE).abs() < 1e-6);

    // Speed, loop and pause are jumps too; going round in the loop is none.
    for (n, command) in [Command::Speed(0.5), Command::Loop(Some((480_000, 490_000))), Command::Pause].into_iter().enumerate() {
        p.playback.send(command);
        (0..60).for_each(|_| {
            p.block();
        });
        assert_eq!(after.jump + 1 + n as u32, p.playback.position().unwrap().jump);
    }
    let paused = p.playback.position().unwrap();
    assert_eq!(0.0, paused.speed);
    assert_eq!(paused.position_sec, paused.position_at(paused.at_us + 5e6));
}

#[test]
fn every_seek_counts_however_short() {
    let mut p = Player::new();
    p.playback.send(Command::Play);
    p.block();
    let before = p.playback.position().unwrap();
    p.playback.send(Command::Seek(512 + 100));
    let jumped = p.block();
    let after = p.playback.position().unwrap();
    assert_eq!((before.jump + 1, jumped), (after.jump, after.jump_at_us));
    // What does not move the song is none.
    p.playback.send(Command::ToneGain(0.5));
    p.playback.send(Command::Tone(None));
    p.block();
    assert_eq!(after.jump, p.playback.position().unwrap().jump);
}

#[test]
fn the_page_reads_it_as_json_fields() {
    let mut p = Player::new();
    p.playback.send(Command::Play);
    p.block();
    let json = serde_json::to_value(p.playback.position().unwrap()).unwrap();
    for field in ["atUs", "positionSec", "speed", "loopStartSec", "loopEndSec", "jump", "jumpAtUs"] {
        assert!(json.get(field).is_some(), "{field}");
    }
}
