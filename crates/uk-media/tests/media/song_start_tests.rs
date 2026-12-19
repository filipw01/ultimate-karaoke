//! A song whose picture ran ahead of it starts as exactly as one whose picture waited: the same first click, at the same
//! moment of the clock. Recorded with the real libmpv on a silent output of a sound server of its own.

use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use uk_media::{Cancel, MediaState, SongMedia, resolve};

use crate::two_tracks_tests::{CLICK_EVERY, RATE, Recorder, clicks_in, game, wav};
use crate::wait_until;

/// Game time of the first click of the vocals.
const FIRST_CLICK_SEC: f64 = (CLICK_EVERY / 2) as f64 / RATE as f64;

/// The stems of a song with clicks, and a video of its own that begins a second before the song.
fn song_with_a_video(dir: &std::path::Path) -> SongMedia {
    let click = |i: usize| if i % CLICK_EVERY == CLICK_EVERY / 2 { 0.5 } else { 0.0 };
    let video = dir.join("video.mp4");
    let made = Command::new("ffmpeg")
        .args(["-v", "error", "-f", "lavfi", "-i", "testsrc=size=320x180:rate=25", "-t", "40", "-pix_fmt", "yuv420p"])
        .arg(&video)
        .status()
        .expect("ffmpeg");
    assert!(made.success());
    SongMedia {
        audio_path: Some(wav(dir.join("vocals.wav"), 30.0, |i| [click(i), 0.0])),
        instrumental_path: Some(wav(dir.join("instrumental.wav"), 30.0, |i| [0.0, click(i)])),
        video_path: Some(video),
        video_gap_sec: 1.0,
        ..Default::default()
    }
}

/// One start: when the clock said the first click was due, on the wall clock.
fn start(channel: &uk_media::MediaChannel, song: &SongMedia, ahead: bool) -> Instant {
    channel.load(resolve(song, 720).unwrap(), &Cancel::default()).unwrap();
    channel.set_picture_ahead(ahead);
    sleep(Duration::from_secs(2));
    assert_eq!(channel.state(), MediaState::Ready, "nothing of the song played before its start");
    let clock = channel.clock().unwrap();
    channel.play();
    let mut before = (Instant::now(), clock.position_sec());
    let due = loop {
        let now = (Instant::now(), clock.position_sec());
        if now.1 >= FIRST_CLICK_SEC {
            let part = (FIRST_CLICK_SEC - before.1) / (now.1 - before.1).max(1e-9);
            break before.0 + (now.0 - before.0).mul_f64(part.clamp(0.0, 1.0));
        }
        before = now;
        sleep(Duration::from_micros(500));
    };
    sleep(Duration::from_millis(1200));
    let drift_sec = channel.visual_drift_sec();
    assert!(drift_sec.abs() < 0.1, "the picture is with the song again: {drift_sec}");
    channel.pause();
    wait_until("it is paused", || channel.state() == MediaState::Paused);
    due
}

#[test]
#[ignore = "inside tools/own-sound.sh: for a silent output, which it makes; with pactl, pacat, parec and ffmpeg"]
fn recorded_a_song_starts_as_exactly_after_its_picture_ran_ahead() {
    let channel = game().expect("libmpv");
    let dir = tempfile::tempdir().unwrap();
    let song = song_with_a_video(dir.path());
    let recorder = Recorder::start();
    // Silence played all along keeps the output running, so that the recording's samples are the wall clock's time.
    let mut running = Command::new("pacat")
        .args(["--raw", "--format=s16le", "--channels=2", &format!("--rate={RATE}"), &format!("--device={}", recorder.sink)])
        .stdin(Stdio::from(std::fs::File::open("/dev/zero").unwrap()))
        .spawn()
        .expect("pacat");
    sleep(Duration::from_millis(500));
    let recording_began = Instant::now();
    channel.set_routing(&format!("pipewire/{}", recorder.sink), 2, 0);
    let mut due = vec![];
    for round in 0..20 {
        let ahead = round % 2 == 1;
        due.push((ahead, start(&channel, &song, ahead)));
    }
    channel.unload();
    let _ = running.kill();
    let _ = running.wait();
    let sound = recorder.end();

    // The first click of each start is the one with a long silence before it.
    let clicks = clicks_in(&sound, 0);
    let firsts: Vec<usize> = clicks
        .iter()
        .enumerate()
        .filter(|(i, (at, _))| *i == 0 || at - clicks[i - 1].0 > RATE as usize)
        .map(|(_, (at, _))| *at)
        .collect();
    assert_eq!(firsts.len(), due.len(), "one start each, and nothing heard while the picture ran ahead");
    let late_ms: Vec<(bool, f64)> = firsts
        .iter()
        .zip(&due)
        .map(|(at, (ahead, due))| {
            let heard = recording_began + Duration::from_secs_f64(*at as f64 / f64::from(RATE));
            (*ahead, (heard.duration_since(*due).as_secs_f64() - due.duration_since(heard).as_secs_f64()) * 1000.0)
        })
        .collect();
    println!("first click after the clock said so, ms (ahead, late): {late_ms:.1?}");
    // The median and how many starts lie further than 8 ms from it.
    let median = |ahead: bool| {
        let mut of: Vec<f64> = late_ms.iter().filter(|(a, _)| *a == ahead).map(|(_, ms)| *ms).collect();
        of.sort_by(f64::total_cmp);
        let median = (of[(of.len() - 1) / 2] + of[of.len() / 2]) / 2.0;
        (median, of.iter().filter(|ms| (*ms - median).abs() > 8.0).count())
    };
    let ((waited, waited_off), (ran, ran_off)) = (median(false), median(true));
    println!("picture waited: {waited:.1} ms ({waited_off} off), ran ahead: {ran:.1} ms ({ran_off} off)");
    // Each start scatters by some milliseconds: the clock is read every half millisecond, the recorder takes 20 ms blocks.
    // Now and then a start's first click comes 30–50 ms before the clock says so, whichever way the picture went (on
    // 2026-12-19: 10 of 70 starts, 6 ahead and 4 not; none in some runs of 20). The median does not see them.
    assert!((ran - waited).abs() < 4.0, "as exact as before: {ran:.1} against {waited:.1} ms");
    assert!(ran_off <= 3 && waited_off <= 3, "most starts alike");
}
