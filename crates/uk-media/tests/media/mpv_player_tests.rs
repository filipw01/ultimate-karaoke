//! The real libmpv, without a sound (`null` output) and without a window.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tempfile::TempDir;
use uk_media::mpv::MpvPlayerFactory;
use uk_media::youtube::{YouTubeResolver, YtDlp, YtDlpAnswer};
use uk_media::{
    Cancel, ChannelKind, FrameBus, LoadOptions, MediaChannel, MediaError, MediaPlayer, MediaSource, MediaState, PlayerEvent,
    PlayerFactory, SongMedia, resolve,
};

use crate::wait_until;
use server::{Answer, Request, StreamServer, now};

#[path = "../support/stream_server.rs"]
mod server;

const SILENT: &str = "null";

fn factory(youtube: YouTubeResolver) -> Option<Arc<MpvPlayerFactory>> {
    match MpvPlayerFactory::new(&[], youtube) {
        Ok(factory) => Some(Arc::new(factory)),
        Err(error) => {
            eprintln!("skipped: {error}");
            None
        }
    }
}

fn local() -> Option<Arc<MpvPlayerFactory>> {
    factory(YouTubeResolver::new(YtDlp::default))
}

/// A tone in mono, 16 bits, 8 kHz.
fn wav(seconds: f64) -> Vec<u8> {
    let samples = (seconds * 8000.0) as u32;
    let mut out = vec![];
    out.extend(b"RIFF");
    out.extend((36 + samples * 2).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend([1, 0, 1, 0]);
    out.extend(8000u32.to_le_bytes());
    out.extend(16000u32.to_le_bytes());
    out.extend([2, 0, 16, 0]);
    out.extend(b"data");
    out.extend((samples * 2).to_le_bytes());
    for i in 0..samples {
        let sample = (f64::from(i) * 440.0 / 8000.0 * std::f64::consts::TAU).sin() * 16000.0;
        out.extend((sample as i16).to_le_bytes());
    }
    out
}

fn wav_file(dir: &TempDir, seconds: f64) -> PathBuf {
    let path = dir.path().join("tone, with: odd; signs %.wav");
    std::fs::write(&path, wav(seconds)).unwrap();
    path
}

/// A small silent video, or `None` without ffmpeg.
fn video_file(dir: &Path, seconds: u32) -> Option<PathBuf> {
    let path = dir.join("video.mp4");
    let source = format!("testsrc=size=320x180:rate=25:duration={seconds}");
    let arguments = ["-v", "error", "-f", "lavfi", "-i", &source, "-pix_fmt", "yuv420p", "-movflags", "+faststart"];
    let made = Command::new("ffmpeg").args(arguments).arg(&path).status().is_ok_and(|status| status.success());
    if !made {
        eprintln!("skipped: no ffmpeg");
    }
    made.then_some(path)
}

type Heard = Arc<Mutex<Vec<PlayerEvent>>>;

fn player(factory: &MpvPlayerFactory) -> (Arc<dyn MediaPlayer>, Heard) {
    let heard = Heard::default();
    let hear = heard.clone();
    let player = factory.create("test", None, Arc::new(move |e| hear.lock().unwrap().push(e))).unwrap();
    player.set_audio_device(SILENT);
    (player, heard)
}

fn load(player: &Arc<dyn MediaPlayer>, path: &Path) {
    player.load(&MediaSource::file(path), &LoadOptions::default(), &Cancel::default()).unwrap();
}

#[test]
fn plays_pauses_seeks_and_ends() {
    let Some(factory) = local() else { return };
    let dir = tempfile::tempdir().unwrap();
    let (player, heard) = player(&factory);

    load(&player, &wav_file(&dir, 3.0));
    assert_eq!(player.state(), MediaState::Ready);
    wait_until("the length is known", || player.duration_sec().is_some_and(|d| (d - 3.0).abs() < 0.1));

    player.play();
    wait_until("it plays", || player.state() == MediaState::Playing && player.position_sec() > 0.2);
    // A sine at about half of full scale: RMS 0.35.
    wait_until("the level is measured", || (player.level_rms() - 0.35).abs() < 0.05);
    player.pause();
    wait_until("it is paused", || player.state() == MediaState::Paused);
    wait_until("no level while paused", || player.level_rms() == 0.0);
    player.seek(2.5);
    wait_until("it is there", || (player.position_sec() - 2.5).abs() < 0.05);
    player.play();
    wait_until("it ends", || player.state() == MediaState::Ended);

    let heard = heard.lock().unwrap().clone();
    assert_eq!(heard.last(), Some(&PlayerEvent::Ended));
    assert_eq!(heard.iter().filter(|e| **e == PlayerEvent::Ended).count(), 1);
}

#[test]
fn starts_and_stops_inside_the_file() {
    let Some(factory) = local() else { return };
    let dir = tempfile::tempdir().unwrap();
    let (player, _) = player(&factory);
    let options = LoadOptions { start_sec: 1.0, end_sec: Some(1.5), ..Default::default() };
    player.load(&MediaSource::file(wav_file(&dir, 3.0)), &options, &Cancel::default()).unwrap();

    wait_until("it starts at 1 s", || (player.position_sec() - 1.0).abs() < 0.1);
    player.play();
    wait_until("it ends", || player.state() == MediaState::Ended);
    assert!(player.position_sec() < 1.6, "{}", player.position_sec());
}

#[test]
fn plays_again_after_the_end_and_after_unload() {
    let Some(factory) = local() else { return };
    let dir = tempfile::tempdir().unwrap();
    let (player, _) = player(&factory);
    let file = wav_file(&dir, 0.5);
    for _ in 0..2 {
        load(&player, &file);
        player.play();
        wait_until("it ends", || player.state() == MediaState::Ended);
    }
    load(&player, &file);
    player.unload();
    assert_eq!(player.state(), MediaState::Idle);
    load(&player, &file);
    assert_eq!(player.state(), MediaState::Ready);
}

#[test]
fn a_missing_or_unreadable_file_says_why() {
    let Some(factory) = local() else { return };
    let dir = tempfile::tempdir().unwrap();
    let junk = dir.path().join("junk.mp3");
    std::fs::write(&junk, "this is not music").unwrap();
    for path in [dir.path().join("gone.mp3"), junk] {
        let (player, heard) = player(&factory);
        let result = player.load(&MediaSource::file(&path), &LoadOptions::default(), &Cancel::default());
        let Err(MediaError::Failed(why)) = result else { panic!("{path:?}: {result:?}") };
        assert!(!why.is_empty());
        assert_eq!(player.state(), MediaState::Error);
        assert_eq!(heard.lock().unwrap().last(), Some(&PlayerEvent::Error(why)));
    }
}

#[test]
fn speed_and_device_change_while_playing() {
    let Some(factory) = local() else { return };
    let dir = tempfile::tempdir().unwrap();
    let (player, heard) = player(&factory);
    load(&player, &wav_file(&dir, 10.0));
    player.set_speed(0.5);
    player.play();
    wait_until("it plays", || player.position_sec() > 0.2);
    let (start, from) = (Instant::now(), player.position_sec());
    std::thread::sleep(Duration::from_millis(1000));
    let rate = (player.position_sec() - from) / start.elapsed().as_secs_f64();
    assert!((rate - 0.5).abs() < 0.15, "half speed, not {rate}");

    player.set_audio_device("null/other");
    player.set_channel_routing(6, 2);
    let from = player.position_sec();
    wait_until("it goes on", || player.position_sec() > from + 0.3);
    assert!(!heard.lock().unwrap().iter().any(|e| matches!(e, PlayerEvent::Error(_))));
}

#[test]
fn the_outputs_start_with_the_system_default() {
    let Some(factory) = local() else { return };
    assert_eq!(player(&factory).0.list_audio_devices()[0].id, "auto");
}

#[test]
fn draws_the_picture_once_for_everyone() {
    let Some(factory) = local() else { return };
    let dir = tempfile::tempdir().unwrap();
    let Some(video) = video_file(dir.path(), 2) else { return };
    let bus = FrameBus::new();
    let source = bus.new_source();
    bus.set_source(Some(&source));
    let player = factory.create("picture", Some(source), Arc::new(|_| {})).unwrap();

    load(&player, &video);
    wait_until("the first frame is there before it plays", || bus.latest().is_some());
    player.play();
    wait_until("it ends", || player.state() == MediaState::Ended);

    let last = bus.latest().unwrap();
    assert_eq!((last.width, last.height), (320, 180));
    let row = &last.bytes()[..last.width * 4];
    assert!(row.chunks(4).any(|pixel| pixel[..3] != row[..3]), "a test picture has colours");
    assert!((45..=52).contains(&bus.published()), "{} of 50 frames", bus.published());
}

// ── YouTube's streams through our reader ────────────────────────────────────

fn youtube(server: &StreamServer) -> Option<Arc<MpvPlayerFactory>> {
    let answer = server.yt_dlp();
    let run = move |arguments: &[String]| Ok(YtDlpAnswer { success: true, stdout: answer(arguments), stderr: String::new() });
    factory(YouTubeResolver::with(Arc::new(run), now))
}

/// Long enough for several pieces: 16 kB a second.
const LONG: f64 = 200.0;

#[test]
fn a_stream_plays_and_survives_a_refusal_in_mid_song() {
    let rule = |r: &Request| if r.lookup == 1 && r.from > 0 { Answer::Status(403) } else { Answer::Serve };
    let server = StreamServer::start(&[("audio", wav(LONG))], rule);
    let Some(factory) = youtube(&server) else { return };
    let (player, heard) = player(&factory);
    player.load(&MediaSource::YouTube("abc".into()), &LoadOptions::default(), &Cancel::default()).unwrap();
    assert_eq!(player.state(), MediaState::Ready);

    player.play();
    player.seek(LONG - 1.0);
    wait_until("it ends", || player.state() == MediaState::Ended);
    assert_eq!(server.lookups(), 2);
    assert!(!heard.lock().unwrap().iter().any(|e| matches!(e, PlayerEvent::Error(_))));
}

#[test]
fn a_stream_that_breaks_off_for_good_is_an_error_not_the_end() {
    let rule = |r: &Request| if r.from > 0 { Answer::Status(403) } else { Answer::Serve };
    let server = StreamServer::start(&[("audio", wav(LONG))], rule);
    let Some(factory) = youtube(&server) else { return };
    let (player, heard) = player(&factory);
    player.load(&MediaSource::YouTube("abc".into()), &LoadOptions::default(), &Cancel::default()).unwrap();

    player.play();
    player.seek(LONG - 1.0);
    wait_until("it fails", || player.state() == MediaState::Error);
    let heard = heard.lock().unwrap().clone();
    assert!(matches!(heard.last(), Some(PlayerEvent::Error(why)) if why.contains("HTTP error 403")), "{heard:?}");
}

/// The sound as a second track: both play, from one lookup.
#[test]
fn picture_and_sound_are_two_streams_of_one_song() {
    let dir = tempfile::tempdir().unwrap();
    let Some(video) = video_file(dir.path(), 4) else { return };
    let server = StreamServer::start(&[("video", std::fs::read(video).unwrap()), ("audio", wav(4.0))], |_| Answer::Serve);
    let Some(factory) = youtube(&server) else { return };
    let channel = MediaChannel::new(ChannelKind::Game, factory, |_| {});
    channel.set_routing(SILENT, 2, 0);
    let song = SongMedia { youtube_id: Some("abc".into()), video_gap_sec: 1.0, ..Default::default() };
    channel.load(resolve(&song, 720).unwrap(), &Cancel::default()).unwrap();

    channel.play();
    wait_until("the sound is there", || channel.level_rms() > 0.2);
    wait_until("the picture is there", || channel.frames().published() > 10);
    let clock = channel.clock().unwrap();
    assert!(clock.position_sec() < channel.position_sec() - 0.9, "game time begins after the gap");
    wait_until("it ends", || channel.state() == MediaState::Ended);
    assert_eq!(server.lookups(), 1);
}

/// An mp3 with a separate video: two players, the picture follows the sound.
#[test]
fn a_separate_picture_stays_with_the_sound() {
    let Some(factory) = local() else { return };
    let dir = tempfile::tempdir().unwrap();
    let Some(video) = video_file(dir.path(), 8) else { return };
    let channel = MediaChannel::new(ChannelKind::Game, factory, |_| {});
    channel.set_routing(SILENT, 2, 0);
    let song =
        SongMedia { audio_path: Some(wav_file(&dir, 6.0)), video_path: Some(video), video_gap_sec: 1.5, ..Default::default() };
    channel.load(resolve(&song, 720).unwrap(), &Cancel::default()).unwrap();
    channel.play();
    wait_until("the picture runs", || channel.frames().published() > 25);
    std::thread::sleep(Duration::from_secs(2));
    assert!(channel.visual_drift_sec().abs() < 0.1, "{} s apart", channel.visual_drift_sec());
    channel.unload();
    assert_eq!(channel.state(), MediaState::Idle);
}

#[test]
fn giving_up_during_a_lookup_returns_at_once() {
    let answer = |_: &[String]| {
        std::thread::sleep(Duration::from_secs(3));
        Err(MediaError::Failed("too late".into()))
    };
    let Some(factory) = factory(YouTubeResolver::with(Arc::new(answer), now)) else { return };
    let (player, heard) = player(&factory);
    let cancel = Cancel::default();
    let start = Instant::now();
    std::thread::scope(|scope| {
        let loading = scope.spawn(|| player.load(&MediaSource::YouTube("abc".into()), &LoadOptions::default(), &cancel));
        wait_until("it loads", || player.state() == MediaState::Loading);
        cancel.cancel();
        assert_eq!(loading.join().unwrap(), Err(MediaError::Cancelled));
    });
    assert!(start.elapsed() < Duration::from_secs(1));
    assert_eq!(player.state(), MediaState::Idle);
    assert!(!heard.lock().unwrap().iter().any(|e| matches!(e, PlayerEvent::Error(_))), "not a failure");
}
