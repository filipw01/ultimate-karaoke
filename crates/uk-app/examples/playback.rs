//! Plays songs from Load to the scores as the party does, without a window: the real player, a recorded voice instead of
//! the microphone, and a display that counts pictures and writes down its messages. Then it stops in every state and looks
//! what is left, and lets the music between the songs play.
//!
//! `cargo run -p uk-app --example playback -- <chart.txt> [--voice voice.wav] [--device <mpv's id>] [--rounds 3] [--late-ms 0]
//! [--messages]`
//!
//! The song plays to its end each round, so choose a short one and a `--device` nobody listens to, for example a null sink
//! (`pactl load-module module-null-sink sink_name=quiet`, then `--device pipewire/quiet`). The voice has to begin with the
//! song; without one the chart is sung by a generated voice, a little flat and as late as you say. A perfect one hides small
//! differences.

#[path = "../tests/app/voice.rs"]
mod voice;

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

use uk_app::playback::{LoadError, Media, Music, Playback, PlaybackEvent, Screen};
use uk_app::ports::{Channel, Microphones, Speakers};
use uk_app::rehearsal::{RecordedMics, Recording, VirtualClock, sing};
use uk_app::stage::Stage;
use uk_app::{RECOGNITION_MS, core_now_sec};
use uk_audio::editor::decode;
use uk_core::displays::DisplayId;
use uk_core::game::{Difficulty, Singer};
use uk_core::playback::PlaybackState;
use uk_core::players::PlayerConfig;
use uk_core::screens::{GameMessage, MicReading, ScoreMessage, ScreenSettings};
use uk_core::songs::Song;
use uk_core::songs::ultrastar_parser::{parse_notes, parse_song};
use uk_media::mpv::MpvPlayerFactory;
use uk_media::youtube::{YouTubeResolver, YtDlp};
use uk_media::{Frame, MediaState, PlayerFactory};
use uk_store::documents::ChannelOutput;
use uk_store::read_chart;

type Failure = Box<dyn std::error::Error>;

/// Microphones that hear the recording at the place where the song is.
struct SongMics {
    inner: RecordedMics,
    clock: VirtualClock,
    media: Arc<Media>,
    heard_sec: Mutex<f64>,
}

impl Microphones for SongMics {
    fn players(&self) -> Vec<PlayerConfig> {
        self.inner.players()
    }
    fn mic_delay_ms(&self, player_id: i32) -> f64 {
        self.inner.mic_delay_ms(player_id)
    }
    fn output_latency_ms(&self) -> f64 {
        0.0
    }
    fn start(&self, player_ids: &[i32]) {
        *self.heard_sec.lock().unwrap() = 0.0;
        self.inner.start(player_ids);
    }
    fn read(&self, readings: &mut Vec<MicReading>) {
        let mut heard_sec = self.heard_sec.lock().unwrap();
        let now_sec = self.media.game.clock().map_or(0.0, |clock| clock.position_sec()).max(*heard_sec);
        self.clock.pass_us(((now_sec - *heard_sec) * 1e6) as u64);
        *heard_sec = now_sec;
        self.inner.read(readings);
    }
    fn stop(&self) {
        self.inner.stop();
    }
}

#[derive(Clone, Default)]
struct TestDisplay {
    pictures: Arc<AtomicUsize>,
    told: Arc<Mutex<Vec<GameMessage>>>,
}

impl Screen for TestDisplay {
    fn show(&self, _: &Arc<Frame>) {
        self.pictures.fetch_add(1, Relaxed);
    }
    fn clear(&self) {}
}

impl TestDisplay {
    /// The messages without the ticks, as words.
    fn story(&self) -> Vec<String> {
        let mut story: Vec<String> = vec![];
        for message in &*self.told.lock().unwrap() {
            let word = match message {
                GameMessage::Tick(_) => "ticks".into(),
                GameMessage::Stage(s) if s.countdown > 0 => format!("{}", s.countdown),
                GameMessage::Stage(s) => format!("{:?}{}", s.state, if s.has_video { "+video" } else { "" }),
                other => {
                    let json = serde_json::to_value(other).unwrap_or_default();
                    json["type"].as_str().map_or_else(|| "?".into(), |t| format!("[{t}]"))
                }
            };
            if story.last() != Some(&word) {
                story.push(word);
            }
        }
        story
    }

    fn score(&self) -> Option<String> {
        let told = self.told.lock().unwrap();
        told.iter().rev().find_map(|m| if let GameMessage::Score(s) = m { rows(s) } else { None })
    }
}

fn rows(score: &ScoreMessage) -> Option<String> {
    serde_json::to_string(&score.rows).ok()
}

/// Of the first singer.
fn score_of(rows: &str) -> Option<i64> {
    serde_json::from_str::<serde_json::Value>(rows).ok()?[0]["score"].as_i64()
}

/// Everything of one evening.
struct Evening {
    media: Arc<Media>,
    playback: Playback,
    stage: Arc<Stage>,
    display: TestDisplay,
    problems: Arc<Mutex<Vec<PlaybackEvent>>>,
}

struct Set {
    factory: Arc<dyn PlayerFactory>,
    device: String,
    song: Song,
    recording: Recording,
}

impl Set {
    fn begin(&self) -> Evening {
        let media = Media::new(self.factory.clone());
        let quiet = ChannelOutput { mpv_device_id: self.device.clone(), gain: 0.3, ..ChannelOutput::default() };
        media.route(Channel::Game, &quiet);
        let clock = VirtualClock::default();
        let recordings = BTreeMap::from([(1, self.recording.clone())]);
        let inner = RecordedMics::new(clock.clone(), recordings, RECOGNITION_MS).with_difficulty(Difficulty::Medium);
        let mics = SongMics { inner, clock, media: media.clone(), heard_sec: Mutex::default() };
        let display = TestDisplay::default();
        let told = display.told.clone();
        let send = Box::new(move |_, message: &GameMessage| told.lock().unwrap().push(message.clone()));
        let notice = |event| log::debug!("{event:?}");
        let settings = ScreenSettings::default();
        let stage = Arc::new(Stage::new(Arc::new(mics), settings, core_now_sec, send, notice));
        stage.set_assignments(vec![(DisplayId::Beamer1, vec![1])]);
        stage.set_singers(vec![Singer { player_id: 1, voice: 0 }]);
        stage.open_display(DisplayId::Beamer1);
        stage.run();
        let problems: Arc<Mutex<Vec<PlaybackEvent>>> = Arc::default();
        let heard = problems.clone();
        let playback = Playback::start(
            media.clone(),
            stage.clone(),
            |_| None,
            move |event| {
                if matches!(event, PlaybackEvent::Stopped { .. }) {
                    heard.lock().unwrap().push(event);
                }
            },
        );
        Evening { media, playback, stage, display, problems }
    }
}

impl Evening {
    fn load(&self, song: &Song) -> Result<(), LoadError> {
        self.playback.load(song, || Ok(song.clone()))
    }

    fn wait_for(&self, state: PlaybackState) {
        let began = Instant::now();
        while self.stage.view().state != state {
            assert!(began.elapsed() < Duration::from_secs(600), "{state:?} never came");
            sleep(Duration::from_millis(5));
        }
    }
}

/// What this process has running.
#[derive(Debug, PartialEq)]
struct Left {
    threads: usize,
    processes: usize,
    streams: usize,
}

fn left() -> Left {
    let threads: Vec<_> = std::fs::read_dir("/proc/self/task").into_iter().flatten().flatten().map(|t| t.path()).collect();
    let children = threads.iter().filter_map(|t| std::fs::read_to_string(t.join("children")).ok());
    let processes = children.map(|c| c.split_whitespace().count()).sum();
    // mpv's streams carry the app's name and no process number.
    let streams = Command::new("pactl").env("LC_ALL", "C").args(["list", "sink-inputs"]).output();
    let streams =
        streams.map_or(0, |o| String::from_utf8_lossy(&o.stdout).matches("application.name = \"Ultimate Karaoke\"").count());
    Left { threads: threads.len(), processes, streams }
}

/// The sound server takes a moment to forget a stream.
fn left_after_a_moment(before: &Left) -> Left {
    let began = Instant::now();
    loop {
        let now = left();
        if now == *before || began.elapsed() > Duration::from_secs(2) {
            return now;
        }
        sleep(Duration::from_millis(50));
    }
}

fn main() -> Result<(), Failure> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let chart = args.first().ok_or("which chart? playback <chart.txt> [--voice voice.wav] [--device id] [--rounds 3]")?;
    let rounds: usize = value("--rounds").map_or(Ok(3), |n| n.parse())?;

    let late_ms: f64 = value("--late-ms").map_or(Ok(0.0), |n| n.parse())?;

    let text = read_chart(Path::new(chart))?;
    let song = parse_song(chart, "example", &text).ok_or("this is no song")?;
    let song = Song { notes: Some(parse_notes(&text)), ..song };
    let track = song.notes.iter().flatten().next().ok_or("this song has no notes")?;
    let recording = match value("--voice") {
        Some(file) => {
            let audio = decode(Path::new(&file))?;
            let [samples, _] = audio.channels;
            Recording { rate: audio.rate, samples }
        }
        None => {
            let last = track.lines.iter().map(|l| l.end_beat()).max().unwrap_or(0);
            let sec = uk_core::timing::beat_math::seconds_at(f64::from(last), song.bpm, song.gap_ms) + 1.0;
            Recording { rate: 44100, samples: voice::sing(track, song.bpm, song.gap_ms + late_ms, 44100, sec, -30.0) }
        }
    };
    let youtube = YouTubeResolver::new(|| YtDlp { path: Some("yt-dlp".into()), js_runtime: None });
    let factory = Arc::new(MpvPlayerFactory::new(&[], youtube)?);
    let device = value("--device").unwrap_or_else(|| "auto".into());
    let set = Set { factory, device, song, recording };
    let mut passed = true;
    let mut check = |what: &str, is_so: bool, detail: String| {
        passed &= is_so;
        println!("{} {what}{detail}", if is_so { "PASS" } else { "FAIL" });
    };

    // ── The same song, again and again ──────────────────────────────────
    let evening = set.begin();
    let pass = evening.playback.show_on(evening.display.clone());
    let began = Instant::now();
    evening.load(&set.song).map_err(|e| format!("{e:?}"))?;
    println!("loaded in {} ms", began.elapsed().as_millis());
    let (mut stories, mut scores) = (vec![], vec![]);
    for round in 1..=rounds {
        let began = Instant::now();
        evening.stage.play();
        evening.wait_for(PlaybackState::Playing);
        let until_playing = began.elapsed();
        evening.wait_for(PlaybackState::Score);
        let pictures = evening.display.pictures.swap(0, Relaxed);
        println!("round {round}: plays after {} ms, {pictures} pictures", until_playing.as_millis());
        if args.iter().any(|a| a == "--messages") {
            evening
                .display
                .told
                .lock()
                .unwrap()
                .iter()
                .for_each(|m| println!("party {}", serde_json::to_string(m).unwrap_or_default()));
        }
        scores.push(evening.display.score().unwrap_or_default());
        stories.push(evening.display.story());
        evening.display.told.lock().unwrap().clear();
    }
    stories.iter().for_each(|story| println!("messages: {}", story.join(" ")));
    scores.iter().for_each(|score| println!("score: {score}"));
    let points: Vec<i64> = scores.iter().filter_map(|rows| score_of(rows)).collect();
    let spread = points.iter().max().zip(points.iter().min()).map(|(most, least)| most - least);
    // Who sings in the middle of the notes gets the same every time. On the edge of a note it depends on the moment the
    // stage looks, every 16 ms: a beat more or less.
    let allowed = if late_ms == 0.0 { 0 } else { 200 };
    let is_same = points.len() == rounds && spread.is_some_and(|spread| spread <= allowed);
    check("the score is the same every time", is_same, format!(": {points:?}"));
    let recordings = BTreeMap::from([(1, set.recording.clone())]);
    let alone = sing(set.song.clone(), Some(600.0), vec![Singer { player_id: 1, voice: 0 }], recordings, Difficulty::Medium)?;
    if args.iter().any(|a| a == "--messages") {
        alone.iter().for_each(|t| println!("rehearsal {}", serde_json::to_string(&t.message).unwrap_or_default()));
    }
    let alone = alone.iter().find_map(|t| if let GameMessage::Score(s) = &t.message { rows(s) } else { None });
    println!("rehearsal: {}", alone.as_deref().unwrap_or("none"));
    // It looks at other moments, so a beat that is sung half right can count there and not here.
    let close = alone.as_deref().and_then(score_of).zip(points.first().copied()).is_some_and(|(a, b)| (a - b).abs() <= 200);
    check("it is about the one of the rehearsal, which has no player", close, String::new());
    check("nothing broke off", evening.problems.lock().unwrap().is_empty(), String::new());
    drop(pass);
    drop(evening);

    // ── Stopping in every state ─────────────────────────────────────────
    let before = left_after_a_moment(&Left { threads: 1, processes: 0, streams: 0 });
    println!("the libraries' own: {before:?}");
    for state in ["loading", "loaded", "countdown", "playing", "paused", "scores"] {
        let evening = set.begin();
        let pass = evening.playback.show_on(evening.display.clone());
        if state == "loading" {
            std::thread::scope(|scope| {
                let load = scope.spawn(|| evening.load(&set.song));
                while !evening.playback.view().is_loading && !load.is_finished() {
                    std::hint::spin_loop();
                }
                sleep(Duration::from_millis(15));
                evening.playback.cancel_load();
                println!("     {:?}", load.join());
            });
        } else {
            evening.load(&set.song).map_err(|e| format!("{e:?}"))?;
        }
        if !["loading", "loaded"].contains(&state) {
            evening.stage.play();
            sleep(Duration::from_millis(500));
        }
        if ["playing", "paused", "scores"].contains(&state) {
            evening.wait_for(PlaybackState::Playing);
            sleep(Duration::from_secs(1));
        }
        match state {
            "paused" => evening.stage.pause(),
            "scores" => evening.stage.stop(),
            _ => {}
        }
        let during = left();
        let began = Instant::now();
        drop(pass);
        let Evening { media, playback, stage, .. } = evening;
        drop(playback);
        let closed = began.elapsed();
        // Its three empty channels have a waiting thread each.
        drop((stage, media));
        let after = left_after_a_moment(&before);
        check(
            &format!("nothing left after {state}"),
            after == before,
            format!(", closed in {} ms; {during:?}", closed.as_millis()),
        );
        if after != before {
            println!("     left: {after:?}");
        }
    }

    // ── The music between the songs ─────────────────────────────────────
    let evening = set.begin();
    let songs = vec![set.song.clone()];
    let music = Music::start(&evening.media, &evening.playback, true, || false, move || songs.clone(), || {});
    let is_heard = || music.view().song.is_some();
    let comes_to = |heard: bool| {
        let began = Instant::now();
        while is_heard() != heard && began.elapsed() < Duration::from_secs(5) {
            sleep(Duration::from_millis(5));
        }
        (is_heard() == heard, format!(" after {} ms", began.elapsed().as_millis()))
    };
    let (came, after) = comes_to(true);
    check("music while nobody sings", came, after);
    sleep(Duration::from_secs(1));
    let (position_sec, streams) = (evening.media.music.position_sec(), left().streams);
    check("it is played", position_sec > 0.5 && streams == 1, format!(": {position_sec:.2} s, {streams} stream"));
    evening.load(&set.song).map_err(|e| format!("{e:?}"))?;
    evening.stage.play();
    let (gone, after) = comes_to(false);
    check("silence when the countdown begins", gone && evening.media.music.state() == MediaState::Idle, after);
    evening.wait_for(PlaybackState::Playing);
    evening.stage.stop();
    let (came, after) = comes_to(true);
    check("music with the scores", came, after);
    drop(music);
    drop(evening);
    let after = left_after_a_moment(&before);
    check("nothing left of the music", after == before, format!(": {after:?}"));
    if passed { Ok(()) } else { Err("not everything passed".into()) }
}
