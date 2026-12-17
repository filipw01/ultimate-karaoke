//! Ultrastar DJ's seven acceptance items (`docs/02-media-engine.md`) through this crate, on virtual outputs: nothing is
//! heard, no window opens, and it ends by itself. Linux with PipeWire (`pactl`, `parec`) only, on a sound server of its own:
//!
//!     tools/own-sound.sh cargo run --release -p uk-media --example accept -- [--media <folder>] [--youtube <id>] [--drift <seconds>]
//!
//! The folder holds `test_tone.mp3` (330 Hz on the left, another tone on the right), `test_720p30.mp4` and
//! `yt_<id>.json`, yt-dlp's kept `-J` answer: the program never asks YouTube for a lookup itself. Without `--youtube`
//! the local video stands in for it.

mod bench;

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use bench::{Ear, Output};
use uk_media::mpv::MpvPlayerFactory;
use uk_media::youtube::{YouTubeResolver, YtDlpAnswer, reader};
use uk_media::{Cancel, ChannelKind, FrameEvent, MediaChannel, MediaError, MediaState, PlayerEvent, SongMedia, resolve};

struct Results(u32, u32);

impl Results {
    fn add(&mut self, item: &str, passed: bool, measured: String) {
        println!("{} {item}: {measured}", if passed { "PASS" } else { "FAIL" });
        self.0 += u32::from(passed);
        self.1 += 1;
    }
}

fn sleep(seconds: f64) {
    std::thread::sleep(Duration::from_secs_f64(seconds));
}

fn rms(levels: &[f64]) -> f64 {
    (levels.iter().map(|l| l * l).sum::<f64>() / levels.len().max(1) as f64).sqrt()
}

/// Both channels together, as the meter measures.
fn both(ear: &[f64]) -> f64 {
    rms(&ear[..2])
}

struct Args {
    media: PathBuf,
    youtube: Option<String>,
    drift_sec: f64,
}

fn args() -> Args {
    let given: Vec<String> = std::env::args().collect();
    let value = |name: &str| given.iter().position(|a| a == name).and_then(|i| given.get(i + 1)).cloned();
    let media = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../local/media"));
    Args {
        media: value("--media").map_or(media, PathBuf::from),
        youtube: value("--youtube"),
        drift_sec: value("--drift").and_then(|v| v.parse().ok()).unwrap_or(180.0),
    }
}

/// Waits for a steady picture: the time after which it stays within 50 ms, and the last drift.
fn settle(channel: &MediaChannel, seconds: f64) -> (Option<f64>, f64) {
    let start = Instant::now();
    let mut drift = vec![];
    while start.elapsed().as_secs_f64() < seconds {
        drift.push((start.elapsed().as_secs_f64(), channel.visual_drift_sec()));
        sleep(0.05);
    }
    let last_bad = drift.iter().rposition(|(_, d)| d.abs() > 0.05);
    let good_from = last_bad.map_or(Some(0.0), |i| drift.get(i + 1).map(|(at, _)| *at));
    (good_from, drift.last().map_or(f64::NAN, |(_, d)| d * 1000.0))
}

fn percentiles(mut values: Vec<f64>) -> String {
    values.sort_by(f64::total_cmp);
    let at = |q: f64| values[((values.len() - 1) as f64 * q) as usize];
    format!("median {:.0}, p99 {:.0}, highest {:.0} ms of {}", at(0.5), at(0.99), at(1.0), values.len())
}

fn main() {
    bench::stop_after(Duration::from_secs(600));
    let args = args();
    let kept = args.media.clone();
    let youtube = YouTubeResolver::with(
        Arc::new(move |arguments: &[String]| {
            let id = arguments.last().and_then(|url| url.split_once("v=")).map_or("", |(_, id)| id);
            let stdout = std::fs::read_to_string(kept.join(format!("yt_{id}.json")))
                .map_err(|e| MediaError::Failed(format!("no kept lookup of {id}: {e}")))?;
            Ok(YtDlpAnswer { success: true, stdout, stderr: String::new() })
        }),
        SystemTime::now,
    );
    let factory = Arc::new(MpvPlayerFactory::new(&[], youtube.clone()).expect("libmpv"));
    println!("libmpv client API {}, default output {}", factory.version(), bench::default_sink());

    let errors = Arc::new(Mutex::new(vec![]));
    let channel = |kind: ChannelKind| {
        let errors = errors.clone();
        MediaChannel::new(kind, factory.clone(), move |event| {
            if let PlayerEvent::Error(error) = event {
                eprintln!("{kind}: {error}");
                errors.lock().unwrap().push(error);
            }
        })
    };
    let (game, preview) = (channel(ChannelKind::Game), channel(ChannelKind::Preview));
    let (a, b, multi) = (Output::new("uk_media_a", 2), Output::new("uk_media_b", 2), Output::new("uk_media_multi", 6));
    let (ear_a, ear_b, ear_multi) = (Ear::on(&a), Ear::on(&b), Ear::on(&multi));
    let mut results = Results(0, 0);

    let tone = SongMedia { audio_path: Some(args.media.join("test_tone.mp3")), ..Default::default() };
    let video = args.media.join("test_720p30.mp4");
    let (film, name) = match &args.youtube {
        Some(id) => (SongMedia { youtube_id: Some(id.clone()), ..Default::default() }, "YouTube"),
        None => (SongMedia { video_path: Some(video.clone()), ..Default::default() }, "a local video"),
    };
    let load = |channel: &MediaChannel, song: &SongMedia| {
        let start = Instant::now();
        channel.load(resolve(song, 720).expect("a plan"), &Cancel::default()).expect("the song loads");
        start.elapsed().as_millis()
    };

    // The outputs are offered, once each.
    let offered = game.list_audio_devices();
    let of = |sink: &str| offered.iter().filter(|d| uk_media::outputs::sound_server_sink(&d.id) == Some(sink)).count();
    results.add(
        "outputs are offered once each",
        of(&b.name) == 1 && of(&multi.name) == 1 && offered[0].id == "auto",
        offered.iter().map(|d| d.id.as_str()).collect::<Vec<_>>().join(", "),
    );

    // 1 and 2: the film on B with three windows, an mp3 on A, at once.
    let windows: [Arc<AtomicU32>; 3] = Default::default();
    let _windows = windows.clone().map(|window| {
        game.frames().subscribe(move |event| {
            if let FrameEvent::Frame(_) = event {
                window.fetch_add(1, SeqCst);
            }
        })
    });
    let shown = || windows.each_ref().map(|w| w.load(SeqCst));
    game.set_routing(&b.mpv_id(), 2, 0);
    preview.set_routing(&a.mpv_id(), 2, 0);
    let before = reader::stats();
    let took_ms = load(&game, &film);
    load(&preview, &tone);
    game.play();
    preview.play();
    game.seek(40.0); // where the test material is not silent
    sleep(3.0);
    ear_a.clear();
    ear_b.clear();
    let (frames, start) = (shown(), Instant::now());
    let (mut game_levels, mut preview_levels) = (vec![], vec![]);
    while start.elapsed() < Duration::from_secs(8) {
        game_levels.push(game.level_rms());
        preview_levels.push(preview.level_rms());
        sleep(0.05);
    }
    let (on_a, on_b) = (ear_a.rms(), ear_b.rms());
    let in_each: Vec<u32> = shown().iter().zip(frames).map(|(now, then)| now - then).collect();
    let (tone_a, tone_b) = (ear_a.tone(0, 330.0), ear_b.tone(0, 330.0));
    let apart = both(&on_a) > 0.01 && both(&on_b) > 0.005 && tone_b < tone_a / 20.0;
    results.add(
        &format!("1 {name} on B, picture in three windows"),
        apart && in_each.iter().all(|n| *n > 180 && *n == in_each[0]),
        format!("loaded in {took_ms} ms, B {:.4}, frames {in_each:?} in 8 s", both(&on_b)),
    );
    if args.youtube.is_some() {
        let now = reader::stats();
        let (streams, refusals) = (now.streams - before.streams, now.refusals - before.refusals);
        results.add(
            "1 a single download",
            streams == 2 && youtube.lookup_count() == 1,
            format!("{} lookup, {streams} streams, {refusals} refusals", youtube.lookup_count()),
        );
    }
    results.add("2 an mp3 on A at the same time", apart, format!("A {:.4}, its tone on B {tone_b:.5}", both(&on_a)));

    // 6: the meters against what the outputs played.
    let decibels = |meter: &[f64], ear: &[f64]| 20.0 * (rms(meter) / both(ear)).log10();
    let off = (decibels(&preview_levels, &on_a), decibels(&game_levels, &on_b));
    let moves = |levels: &[f64]| levels.iter().copied().fold(0.0, f64::max) > 1.2 * levels.iter().copied().fold(1.0, f64::min);
    results.add(
        "6 meters move with the music on both",
        off.0.abs() < 1.5 && off.1.abs() < 1.5 && moves(&preview_levels) && moves(&game_levels),
        format!("off by {:.2} dB on A and {:.2} dB on B", off.0, off.1),
    );

    // 5: the game moves to A in mid-song.
    preview.unload();
    let (frames, at, start) = (shown()[0], game.position_sec(), Instant::now());
    game.set_routing(&a.mpv_id(), 2, 0);
    let call_ms = start.elapsed().as_millis();
    sleep(1.5);
    ear_a.clear();
    ear_b.clear();
    sleep(1.5);
    let per_sec = f64::from(shown()[0] - frames) / start.elapsed().as_secs_f64();
    let moved = game.position_sec() - at;
    results.add(
        "5 another output in mid-song",
        both(&ear_a.rms()) > 0.005 && both(&ear_b.rms()) < 1e-5 && per_sec > 20.0,
        format!(
            "A {:.4}, B {:.5}, {per_sec:.1} frames/s, song moved {moved:.2} s in {:.2} s, call {call_ms} ms",
            both(&ear_a.rms()),
            both(&ear_b.rms()),
            start.elapsed().as_secs_f64()
        ),
    );

    // The pairs of an output with six channels.
    for offset in [0, 2, 4] {
        preview.set_routing(&multi.mpv_id(), 6, offset);
        load(&preview, &tone);
        preview.play();
        sleep(1.0);
        ear_multi.clear();
        sleep(1.0);
        let on = ear_multi.rms();
        let pair = offset as usize..offset as usize + 2;
        results.add(
            &format!("channels {}–{} of 6", offset + 1, offset + 2),
            on.iter().enumerate().all(|(c, level)| if pair.contains(&c) { *level > 0.01 } else { *level < 1e-5 })
                && ear_multi.tone(pair.start, 330.0) > 20.0 * ear_multi.tone(pair.start + 1, 330.0),
            format!("{:?}", on.iter().map(|l| (l * 1e4).round() / 1e4).collect::<Vec<_>>()),
        );
    }
    preview.unload();

    // 7: `#VIDEOGAP`, the video is the audio.
    load(&game, &SongMedia { video_path: Some(video.clone()), video_gap_sec: 19.5, ..Default::default() });
    let clock = game.clock().expect("a loaded song has a clock");
    sleep(0.3);
    let (file, time) = (game.position_sec(), clock.position_sec());
    game.play();
    let (mut last, mut back, start) = (0.0, 0, Instant::now());
    let mut error = vec![];
    while start.elapsed() < Duration::from_secs(6) {
        let now = clock.position_sec();
        back += u32::from(now < last);
        last = now;
        if start.elapsed() > Duration::from_secs(1) {
            error.push((now - (game.position_sec() - 19.5)).abs() * 1000.0);
        }
        sleep(1.0 / 60.0);
    }
    results.add(
        "7 #VIDEOGAP:19.5, the clock is at 0.0 at 19.5 s in the file",
        (file - 19.5).abs() < 0.05 && time < 0.05 && back == 0,
        format!("file {file:.3}, clock {time:.3}; playing: {} from the last report, {back} times backwards", percentiles(error)),
    );

    // 4 and 3: an mp3 is the audio, the film follows.
    let song = SongMedia { audio_path: tone.audio_path.clone(), ..film.clone() };
    load(&game, &song);
    game.play();
    let aligned = |results: &mut Results, item: &str, seconds: f64| {
        let (after, last) = settle(&game, seconds);
        let text = after.map_or("never within 50 ms".into(), |s| format!("within 50 ms after {s:.2} s"));
        results.add(item, after.is_some_and(|s| s < seconds - 2.0), format!("{text}, at the end {last:.0} ms"));
    };
    aligned(&mut results, "4 both start together", 6.0);
    game.pause();
    sleep(1.0);
    let (at, frames) = (game.position_sec(), shown()[0]);
    sleep(0.5);
    results.add(
        "4 pause stops both",
        game.position_sec() == at && shown()[0] == frames && game.state() == MediaState::Paused,
        format!("at {at:.2} s"),
    );
    game.play();
    aligned(&mut results, "4 resume", 5.0);
    for to in [90.0, 12.0] {
        game.seek(to);
        aligned(&mut results, &format!("4 seek to {to} s"), 8.0);
    }
    let (frames, start) = (shown()[0], Instant::now());
    let mut drift = vec![];
    while start.elapsed().as_secs_f64() < args.drift_sec {
        drift.push(game.visual_drift_sec().abs() * 1000.0);
        sleep(0.05);
    }
    let (end, over) = (drift[drift.len() - 1], drift.iter().filter(|d| **d > 50.0).count());
    results.add(
        &format!("3 mp3 and {name} for {:.0} s", args.drift_sec),
        end < 50.0 && over * 100 < drift.len() && game.frames().has_source(),
        format!(
            "{end:.0} ms at the end, {}, {over} over 50 ms, {:.1} frames/s",
            percentiles(drift),
            f64::from(shown()[0] - frames) / start.elapsed().as_secs_f64()
        ),
    );

    // Not in DJ's list, but its lesson: the output disappears in mid-song.
    game.set_routing(&b.mpv_id(), 2, 0);
    sleep(1.0);
    let at = game.position_sec();
    drop(b);
    sleep(1.5);
    let moved = game.position_sec() - at;
    game.set_routing(&a.mpv_id(), 2, 0);
    sleep(1.0);
    ear_a.clear();
    sleep(1.0);
    results.add(
        "an output unplugged in mid-song, then another one",
        both(&ear_a.rms()) > 0.005,
        format!("the song moved {moved:.2} s without it, then A {:.4}", both(&ear_a.rms())),
    );

    let start = Instant::now();
    game.unload();
    println!("closed in {} ms", start.elapsed().as_millis());
    drop((a, multi));
    results.add("no player reported an error", errors.lock().unwrap().is_empty(), format!("{:?}", errors.lock().unwrap()));
    println!("{} of {} passed, default output {}", results.0, results.1, bench::default_sink());
    if results.0 < results.1 {
        std::process::exit(1);
    }
}
