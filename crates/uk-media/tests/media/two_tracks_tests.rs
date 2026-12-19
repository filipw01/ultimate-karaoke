//! Vocals and instrumental as separate files, with the real libmpv: do they stay together? One test looks at the level, on
//! a `null` output; the others record what is played, on a silent output of the sound server.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread::{JoinHandle, sleep};
use std::time::{Duration, Instant};

use uk_media::mpv::MpvPlayerFactory;
use uk_media::youtube::{YouTubeResolver, YtDlp};
use uk_media::{Cancel, ChannelKind, MediaChannel, MediaState, SongMedia, resolve};

use crate::wait_until;

pub(crate) const RATE: u32 = 48_000;
/// One click every quarter of a second in each file.
pub(crate) const CLICK_EVERY: usize = RATE as usize / 4;
const CLICK: f64 = 0.5;

pub(crate) fn game() -> Option<MediaChannel> {
    match MpvPlayerFactory::new(&[], YouTubeResolver::new(YtDlp::default)) {
        Ok(factory) => Some(MediaChannel::new(ChannelKind::Game, Arc::new(factory), |_| {})),
        Err(error) => {
            eprintln!("skipped: {error}");
            None
        }
    }
}

/// Stereo, 16 bits. `sample(i)` is left and right, −1 to 1.
pub(crate) fn wav(path: PathBuf, seconds: f64, sample: impl Fn(usize) -> [f64; 2]) -> PathBuf {
    let samples = (seconds * f64::from(RATE)) as u32;
    let mut out = b"RIFF".to_vec();
    out.extend((36 + samples * 4).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend([1, 0, 2, 0]);
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 4).to_le_bytes());
    out.extend([4, 0, 16, 0]);
    out.extend(b"data");
    out.extend((samples * 4).to_le_bytes());
    for i in 0..samples as usize {
        sample(i).iter().for_each(|s| out.extend(((s * 32767.0) as i16).to_le_bytes()));
    }
    std::fs::write(&path, out).unwrap();
    path
}

/// The vocals click on the left, the instrumental clicks at the same time on the right.
fn clicks(dir: &Path, vocals_sec: f64, instrumental_sec: f64) -> SongMedia {
    let click = |i: usize| if i % CLICK_EVERY == CLICK_EVERY / 2 { CLICK } else { 0.0 };
    SongMedia {
        audio_path: Some(wav(dir.join("vocals.wav"), vocals_sec, |i| [click(i), 0.0])),
        instrumental_path: Some(wav(dir.join("instrumental.wav"), instrumental_sec, |i| [0.0, click(i)])),
        ..Default::default()
    }
}

fn load(channel: &MediaChannel, song: &SongMedia) {
    channel.load(resolve(song, 720).unwrap(), &Cancel::default()).unwrap();
    assert!(channel.has_separate_tracks());
}

fn play(channel: &MediaChannel, seconds: f64) {
    channel.play();
    wait_until("it plays", || channel.state() == MediaState::Playing);
    sleep(Duration::from_secs_f64(seconds));
}

/// Two tones that cancel each other out, if they are in step: one sample apart they are heard.
fn tones(dir: &Path, vocals_sec: f64, instrumental_sec: f64) -> SongMedia {
    let tone = |i: usize| 0.5 * (i as f64 * 3000.0 / f64::from(RATE) * std::f64::consts::TAU).sin();
    SongMedia {
        audio_path: Some(wav(dir.join("v.wav"), vocals_sec, |i| [tone(i); 2])),
        instrumental_path: Some(wav(dir.join("i.wav"), instrumental_sec, |i| [-tone(i); 2])),
        ..Default::default()
    }
}

#[test]
fn the_tracks_are_in_step_to_the_sample() {
    let Some(channel) = game() else { return };
    channel.set_routing("null", 2, 0);
    let dir = tempfile::tempdir().unwrap();
    load(&channel, &tones(dir.path(), 20.0, 20.0));
    let is_silent = |when: &str| {
        play(&channel, 0.4);
        for _ in 0..10 {
            // One sample apart it is 0.14
            assert!(channel.level_rms() < 0.01, "{when}: {}", channel.level_rms());
            sleep(Duration::from_millis(30));
        }
    };
    is_silent("from the start");
    channel.seek(11.3);
    is_silent("after a jump");
    channel.pause();
    wait_until("it is paused", || channel.state() == MediaState::Paused);
    channel.seek(3.21);
    is_silent("after a jump in pause");

    // Without the second one the first is heard, so the silence above was both of them.
    channel.set_track_gains(1.0, 0.0);
    wait_until("the vocals are heard", || (channel.level_rms() - 0.35).abs() < 0.02);
    channel.seek(8.0);
    play(&channel, 0.4);
    assert!((channel.level_rms() - 0.35).abs() < 0.02, "the faders stay after a jump: {}", channel.level_rms());
}

#[test]
fn a_broken_instrumental_leaves_the_vocals() {
    let Some(channel) = game() else { return };
    channel.set_routing("null", 2, 0);
    let dir = tempfile::tempdir().unwrap();
    let junk = dir.path().join("junk.mp3");
    std::fs::write(&junk, "this is not music").unwrap();
    for broken in [dir.path().join("gone.mp3"), junk] {
        let song = SongMedia { instrumental_path: Some(broken), ..tones(dir.path(), 3.0, 3.0) };
        channel.load(resolve(&song, 720).unwrap(), &Cancel::default()).unwrap();
        assert!(!channel.has_separate_tracks());
        play(&channel, 0.3);
        wait_until("the vocals are heard", || (channel.level_rms() - 0.35).abs() < 0.02);
        wait_until("it ends", || channel.state() == MediaState::Ended);
    }
    // Broken vocals are a broken song.
    let song = SongMedia { audio_path: Some(dir.path().join("gone.mp3")), ..tones(dir.path(), 3.0, 3.0) };
    assert!(channel.load(resolve(&song, 720).unwrap(), &Cancel::default()).is_err());
    assert_eq!(channel.state(), MediaState::Error);
}

#[test]
fn the_vocals_say_when_the_song_ends() {
    let Some(channel) = game() else { return };
    channel.set_routing("null", 2, 0);
    let dir = tempfile::tempdir().unwrap();
    for (vocals_sec, instrumental_sec) in [(3.0, 1.0), (3.0, 6.0)] {
        load(&channel, &tones(dir.path(), vocals_sec, instrumental_sec));
        let clock = channel.clock().unwrap();
        play(&channel, 0.0);
        let mut last = 0.0;
        while channel.state() == MediaState::Playing {
            let now = clock.position_sec();
            assert!(now >= last, "back from {last} to {now}");
            last = now;
            sleep(Duration::from_millis(2));
        }
        assert_eq!(channel.state(), MediaState::Ended);
        assert!((2.5..3.1).contains(&last), "instrumental of {instrumental_sec} s: the end was at {last}");
    }
}

#[test]
fn the_tracks_keep_their_mix_on_another_output_and_at_another_speed() {
    let Some(channel) = game() else { return };
    channel.set_routing("null", 2, 0);
    let dir = tempfile::tempdir().unwrap();
    load(&channel, &tones(dir.path(), 20.0, 20.0));
    play(&channel, 0.2);
    let is_heard = |level: f64, when: &str| wait_until(when, || (channel.level_rms() - level * 0.5f64.sqrt() / 2.0).abs() < 0.02);
    is_heard(0.0, "both together are silent");
    channel.set_track_gains(1.0, 0.25);
    is_heard(0.75, "three quarters of the vocals are left");
    channel.set_routing("null/other", 6, 2);
    sleep(Duration::from_millis(500));
    is_heard(0.75, "on another output");
    channel.set_speed(0.8);
    sleep(Duration::from_millis(500));
    is_heard(0.75, "slower");
    channel.set_track_gains(0.0, 1.0);
    is_heard(1.0, "the instrumental alone");
}

// ── What is played, recorded ────────────────────────────────────────────────

/// A silent output of the sound server, and everything that is played on it.
pub(crate) struct Recorder {
    module: String,
    pub(crate) sink: String,
    parec: Child,
    reader: Option<JoinHandle<Vec<u8>>>,
}

impl Recorder {
    pub(crate) fn start() -> Self {
        static MADE: AtomicU32 = AtomicU32::new(0);
        // On the owner's server it would be the default output while the real ones are gone, and other programs would play into
        // it, or be moved away when it goes.
        assert!(std::env::var_os("UK_OWN_SOUND").is_some(), "run inside tools/own-sound.sh: it makes outputs");
        let sink = format!("uk_two_tracks_{}_{}", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed));
        let of_sink = [format!("sink_name={sink}"), format!("rate={RATE}")];
        let made = Command::new("pactl").args(["load-module", "module-null-sink", "channels=2"]).args(of_sink).output().unwrap();
        assert!(made.status.success(), "no silent output: {}", String::from_utf8_lossy(&made.stderr));
        let module = String::from_utf8(made.stdout).unwrap().trim().to_owned();
        let mut parec = Command::new("parec")
            .args(["--raw", "--format=s16le", "--channels=2", "--latency-msec=20"])
            .arg(format!("--rate={RATE}"))
            .arg(format!("--device={sink}.monitor"))
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut sound = parec.stdout.take().unwrap();
        let reader = std::thread::spawn(move || {
            let mut heard = vec![];
            let _ = sound.read_to_end(&mut heard);
            heard
        });
        sleep(Duration::from_millis(300));
        Self { module, sink, parec, reader: Some(reader) }
    }

    pub(crate) fn end(mut self) -> Vec<[f64; 2]> {
        sleep(Duration::from_millis(300));
        self.parec.kill().unwrap();
        let heard = self.reader.take().unwrap().join().unwrap();
        let sample = |at: &[u8]| f64::from(i16::from_le_bytes([at[0], at[1]])) / 32768.0;
        heard.as_chunks::<4>().0.iter().map(|frame| [sample(frame), sample(&frame[2..])]).collect()
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        let _ = self.parec.kill();
        let _ = self.parec.wait();
        let _ = Command::new("pactl").args(["unload-module", &self.module]).status();
    }
}

/// Where the clicks of one side are, and how loud.
pub(crate) fn clicks_in(sound: &[[f64; 2]], side: usize) -> Vec<(usize, f64)> {
    let mut found: Vec<(usize, f64)> = vec![];
    for (at, frame) in sound.iter().enumerate().filter(|(_, frame)| frame[side].abs() > 0.01) {
        match found.last_mut() {
            Some((last, height)) if at - *last < RATE as usize / 50 => {
                if frame[side] > *height {
                    (*last, *height) = (at, frame[side]);
                }
            }
            _ => found.push((at, frame[side])),
        }
    }
    found
}

/// How much later each click of the instrumental came than the one of the vocals.
fn distances_ms(sound: &[[f64; 2]]) -> Vec<f64> {
    let instrumental = clicks_in(sound, 1);
    let nearest =
        |at: usize| instrumental.iter().map(|(other, _)| *other as f64 - at as f64).min_by(|a, b| a.abs().total_cmp(&b.abs()));
    clicks_in(sound, 0).iter().filter_map(|(at, _)| nearest(*at)).map(|samples| samples * 1000.0 / f64::from(RATE)).collect()
}

/// Ten starts, and in each of them a jump and a pause.
#[test]
#[ignore = "inside tools/own-sound.sh: for a silent output, which it makes; with pactl and parec"]
fn recorded_the_tracks_are_never_a_millisecond_apart() {
    let channel = game().expect("libmpv");
    let dir = tempfile::tempdir().unwrap();
    let song = clicks(dir.path(), 30.0, 30.0);
    let recorder = Recorder::start();
    channel.set_routing(&format!("pipewire/{}", recorder.sink), 2, 0);
    let mut starts = vec![];
    let began = Instant::now();
    for _ in 0..10 {
        load(&channel, &song);
        starts.push(began.elapsed());
        play(&channel, 1.5);
        channel.seek(12.34);
        play(&channel, 1.0);
        channel.pause();
        wait_until("it is paused", || channel.state() == MediaState::Paused);
        sleep(Duration::from_millis(200));
        play(&channel, 1.0);
    }
    channel.unload();
    let distances = distances_ms(&recorder.end());
    println!("{} clicks, apart by {distances:.2?} ms", distances.len());
    assert!(distances.len() > 100, "{} clicks", distances.len());
    // Where a jump or a pause cuts a click in two, one side can be missing: then the next one is 250 ms away.
    let far = distances.iter().filter(|ms| ms.abs() >= 1.0).count();
    assert_eq!(far, 0, "of {}", distances.len());
}

/// The instrumental's fader down and up again, beside vocals that stay: no gap, no click, and the clock does not notice.
#[test]
#[ignore = "inside tools/own-sound.sh: for a silent output, which it makes; with pactl and parec"]
fn recorded_a_fader_moves_without_a_gap_or_a_click() {
    let channel = game().expect("libmpv");
    let dir = tempfile::tempdir().unwrap();
    let tone = |i: usize| 0.4 * (i as f64 * 200.0 / f64::from(RATE) * std::f64::consts::TAU).sin();
    let song = SongMedia {
        audio_path: Some(wav(dir.path().join("v.wav"), 20.0, |i| [tone(i), 0.0])),
        instrumental_path: Some(wav(dir.path().join("i.wav"), 20.0, |i| [0.0, tone(i)])),
        ..Default::default()
    };
    let recorder = Recorder::start();
    channel.set_routing(&format!("pipewire/{}", recorder.sink), 2, 0);
    load(&channel, &song);
    play(&channel, 1.0);
    let clock = channel.clock().unwrap();
    let (began, from) = (Instant::now(), clock.position_sec());
    for (step, instrumental) in [0.2, 1.0, 0.5, 0.0, 1.0].into_iter().enumerate() {
        channel.set_track_gains(1.0, instrumental);
        while began.elapsed() < Duration::from_millis(600 * (step as u64 + 1)) {
            let ahead = clock.position_sec() - from - began.elapsed().as_secs_f64();
            assert!(ahead.abs() < 0.05, "the clock jumped by {ahead}");
            sleep(Duration::from_millis(5));
        }
    }
    channel.pause();
    let sound = recorder.end();

    // A tone of 200 Hz at 0.4 bends by 0.00027 from sample to sample; a step to another volume bends at once.
    let bend = |side: usize, range: std::ops::Range<usize>| {
        range.map(|i| (sound[i + 1][side] - 2.0 * sound[i][side] + sound[i - 1][side]).abs()).fold(0.0, f64::max)
    };
    let heard = |side: usize, at: usize| sound[at..at + RATE as usize / 100].iter().any(|frame| frame[side].abs() > 0.3);
    let blocks: Vec<usize> = (0..sound.len() - RATE as usize / 100).step_by(RATE as usize / 100).collect();
    let first = *blocks.iter().find(|at| heard(0, **at)).unwrap() + RATE as usize / 10;
    let last = *blocks.iter().rfind(|at| heard(0, **at)).unwrap() - RATE as usize / 10;
    assert!(last - first > 3 * RATE as usize, "three seconds and more");
    assert!(blocks.iter().filter(|at| (first..last).contains(*at)).all(|at| heard(0, *at)), "the vocals have no gap");
    let (vocals, instrumental) = (bend(0, first..last), bend(1, first..last));
    println!("the sharpest bend: vocals {vocals:.5}, instrumental {instrumental:.5}");
    assert!(vocals < 0.001, "the vocals do not notice: {vocals}");
    assert!(instrumental < 0.03, "at once it would be 0.4: {instrumental}");
    let quiet = blocks.iter().filter(|at| (first..last).contains(*at) && !heard(1, **at)).count();
    assert!(quiet > 100, "and the instrumental did go down: {quiet}");
}

/// A speaker that is pulled out, and another one in its place.
#[test]
#[ignore = "inside tools/own-sound.sh: for silent outputs, which it makes; with pactl and parec"]
fn recorded_both_tracks_go_on_where_the_output_was_lost() {
    let channel = game().expect("libmpv");
    let dir = tempfile::tempdir().unwrap();
    let (pulled, other) = (Recorder::start(), Recorder::start());
    channel.set_routing(&format!("pipewire/{}", pulled.sink), 2, 0);
    load(&channel, &clicks(dir.path(), 30.0, 30.0));
    play(&channel, 1.0);
    channel.set_track_gains(1.0, 0.5);
    sleep(Duration::from_millis(500));
    drop(pulled);
    sleep(Duration::from_millis(700));
    channel.set_routing(&format!("pipewire/{}", other.sink), 2, 0);
    play(&channel, 2.5);
    channel.pause();
    let sound = other.end();
    let (vocals, instrumental) = (clicks_in(&sound, 0), clicks_in(&sound, 1));
    println!("{vocals:.2?}\n{instrumental:.2?}\n{:.2?} ms", distances_ms(&sound));
    assert!(vocals.len() >= 6 && instrumental.len() >= 6, "both go on");
    assert!(distances_ms(&sound).iter().all(|ms| ms.abs() < 1.0));
    let ratio = instrumental[4].1 / vocals[4].1;
    assert!((ratio - 0.5).abs() < 0.05, "and the mix is the same: {ratio}");
}
