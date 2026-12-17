//! A party without sound: players that write down what they are told, a stage with a clock of its own.

use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use uk_app::playback::{Media, Playback, PlaybackEvent, Problem};
use uk_app::ports::Microphones;
use uk_app::rehearsal::VirtualClock;
use uk_app::stage::Stage;
use uk_core::game::{Difficulty, Singer};
use uk_core::playback::PlaybackState;
use uk_core::players::{MicBinding, MicChannelSide, PlayerConfig};
use uk_core::screens::{GameMessage, MicReading, ScreenSettings};
use uk_core::songs::Song;
use uk_core::songs::ultrastar_parser::{parse_notes, parse_song};
use uk_media::{
    Cancel, FrameSource, LoadOptions, MediaError, MediaPlayer, MediaSource, MediaState, OutputDevice, PlayerEvent, PlayerEvents,
    PlayerFactory,
};

const CHART: &str = "#TITLE:T\n#ARTIST:A\n#MP3:a.mp3\n#BPM:150\n#GAP:0\n: 0 10 0 la\n: 40 10 4 la\n- 60\n: 90 10 7 la\nE\n";

/// `/songs/<name>.mp3`
pub fn song(name: &str) -> Song {
    let song = parse_song(&format!("/songs/{name}.txt"), "songs", CHART).unwrap();
    let audio_path = Some(format!("/songs/{name}.mp3"));
    Song { title: name.into(), audio_path, notes: Some(parse_notes(CHART)), ..song }
}

pub fn wait_for(what: &str, is_so: impl Fn() -> bool) {
    let began = Instant::now();
    while !is_so() {
        assert!(began.elapsed() < Duration::from_secs(5), "waited in vain: {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// A file with "broken" in its name fails, "slow" never gets ready.
pub struct FakePlayer {
    pub name: String,
    picture: Option<FrameSource>,
    events: PlayerEvents,
    state: Mutex<State>,
}

#[derive(Clone)]
pub struct State {
    pub state: MediaState,
    /// The file's name.
    pub source: String,
    pub options: LoadOptions,
    pub volume: f64,
    /// Of the vocals and the instrumental, when both are files.
    pub mix: (f64, f64),
    pub device: String,
    pub routing: (u32, u32),
    pub position: f64,
}

impl FakePlayer {
    pub fn get(&self) -> State {
        self.state.lock().unwrap().clone()
    }

    fn set(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.state.lock().unwrap());
    }

    fn enter(&self, state: MediaState) {
        self.set(|s| s.state = state);
        (self.events)(PlayerEvent::State(state));
    }

    /// mpv has closed a file that ended: it does not play any more.
    fn turn(&self, state: MediaState) {
        if !matches!(self.get().state, MediaState::Ended | MediaState::Error) {
            self.enter(state);
        }
    }

    pub fn ends(&self) {
        self.enter(MediaState::Ended);
        (self.events)(PlayerEvent::Ended);
    }

    pub fn breaks(&self, why: &str) {
        self.enter(MediaState::Error);
        (self.events)(PlayerEvent::Error(why.into()));
    }

    pub fn shows_a_frame(&self) {
        let picture = self.picture.as_ref().expect("a player with a picture");
        picture.publish(picture.acquire(4, 4).expect("a free slot"));
    }
}

impl MediaPlayer for FakePlayer {
    fn name(&self) -> &str {
        &self.name
    }

    fn load(&self, source: &MediaSource, options: &LoadOptions, cancel: &Cancel) -> Result<(), MediaError> {
        let name = source.to_string();
        self.enter(MediaState::Loading);
        self.set(|s| {
            s.source = name.clone();
            s.options = options.clone();
            s.position = options.start_sec;
        });
        if name.contains("broken") {
            self.breaks(&format!("{name} is broken"));
            return Err(MediaError::Failed(format!("{name} is broken")));
        }
        while name.contains("slow") {
            if cancel.is_cancelled() {
                return Err(MediaError::Cancelled);
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        self.enter(MediaState::Ready);
        Ok(())
    }

    fn play(&self) {
        self.turn(MediaState::Playing);
    }
    fn pause(&self) {
        self.turn(MediaState::Paused);
    }
    fn unload(&self) {}
    fn seek(&self, position_sec: f64) {
        self.set(|s| s.position = position_sec);
    }
    fn position_sec(&self) -> f64 {
        self.get().position
    }
    fn duration_sec(&self) -> Option<f64> {
        Some(180.0)
    }
    fn state(&self) -> MediaState {
        self.get().state
    }
    fn volume(&self) -> f64 {
        self.get().volume
    }
    fn set_volume(&self, volume: f64) {
        self.set(|s| s.volume = volume);
    }
    fn set_muted(&self, _: bool) {}
    fn has_second_audio(&self) -> bool {
        self.get().options.second_audio.is_some()
    }
    fn set_mix(&self, first: f64, second: f64) {
        self.set(|s| s.mix = (first, second));
    }
    fn speed(&self) -> f64 {
        1.0
    }
    fn set_speed(&self, _: f64) {}
    fn audio_device(&self) -> String {
        self.get().device
    }
    fn set_audio_device(&self, id: &str) {
        self.set(|s| s.device = id.into());
    }
    fn set_channel_routing(&self, total: u32, offset: u32) {
        self.set(|s| s.routing = (total, offset));
    }
    fn level_rms(&self) -> f64 {
        0.0
    }
    fn list_audio_devices(&self) -> Vec<OutputDevice> {
        vec![OutputDevice::system_default()]
    }
}

#[derive(Default)]
pub struct Factory {
    players: Mutex<Vec<Weak<FakePlayer>>>,
    made: AtomicUsize,
}

impl Factory {
    /// Those that were not closed.
    pub fn players(&self) -> Vec<Arc<FakePlayer>> {
        self.players.lock().unwrap().iter().filter_map(Weak::upgrade).collect()
    }

    pub fn names(&self) -> Vec<String> {
        self.players().iter().map(|player| player.name.clone()).collect()
    }

    pub fn player(&self, name: &str) -> Arc<FakePlayer> {
        self.players().into_iter().find(|p| p.name == name).unwrap_or_else(|| panic!("no player {name}"))
    }

    pub fn made(&self) -> usize {
        self.made.load(SeqCst)
    }
}

impl PlayerFactory for Factory {
    fn create(&self, name: &str, picture: Option<FrameSource>, events: PlayerEvents) -> Result<Arc<dyn MediaPlayer>, MediaError> {
        let state = State {
            state: MediaState::Idle,
            source: String::new(),
            options: LoadOptions::default(),
            volume: 0.0,
            mix: (0.0, 0.0),
            device: "auto".into(),
            routing: (2, 0),
            position: 0.0,
        };
        let player = Arc::new(FakePlayer { name: name.into(), picture, events, state: Mutex::new(state) });
        self.players.lock().unwrap().push(Arc::downgrade(&player));
        self.made.fetch_add(1, SeqCst);
        Ok(player)
    }
}

/// One microphone that always hears the same.
struct Hum;

impl Microphones for Hum {
    fn players(&self) -> Vec<PlayerConfig> {
        let mut players: Vec<PlayerConfig> = (1..=4).map(PlayerConfig::new).collect();
        players[0].mic = Some(MicBinding::new("mic", MicChannelSide::Mono));
        players[0].difficulty = Some(Difficulty::Medium);
        players
    }
    fn mic_delay_ms(&self, _: i32) -> f64 {
        0.0
    }
    fn output_latency_ms(&self) -> f64 {
        0.0
    }
    fn start(&self, _: &[i32]) {}
    fn read(&self, readings: &mut Vec<MicReading>) {
        *readings = vec![MicReading { player_id: 1, midi_note: 60.0, level: 0.5 }];
    }
    fn stop(&self) {}
}

pub struct Party {
    pub playback: Playback,
    pub media: Arc<Media>,
    pub stage: Arc<Stage>,
    pub factory: Arc<Factory>,
    pub clock: VirtualClock,
    pub sent: Arc<Mutex<Vec<GameMessage>>>,
    pub events: Arc<Mutex<Vec<PlaybackEvent>>>,
    pub unplugged: Arc<Mutex<Option<String>>>,
}

/// One singer, one beamer.
pub fn party() -> Party {
    let clock = VirtualClock::default();
    let factory = Arc::new(Factory::default());
    let media = Media::new(factory.clone());
    let (sent, events): (Arc<Mutex<Vec<_>>>, Arc<Mutex<Vec<_>>>) = Default::default();
    let unplugged: Arc<Mutex<Option<String>>> = Arc::default();
    let (heard, now) = (sent.clone(), clock.clone());
    let send = Box::new(move |message: &GameMessage| heard.lock().unwrap().push(message.clone()));
    let stage = Stage::new(Arc::new(Hum), ScreenSettings::default(), move || now.now_sec(), send, |_| {});
    let stage = Arc::new(stage);
    stage.set_singers(vec![Singer { player_id: 1, voice: 0 }]);
    stage.show();
    let (told, drive) = (events.clone(), unplugged.clone());
    let missing = move |_: &Song| drive.lock().unwrap().clone();
    let playback = Playback::start(media.clone(), stage.clone(), missing, move |event| told.lock().unwrap().push(event));
    Party { playback, media, stage, factory, clock, sent, events, unplugged }
}

impl Party {
    pub fn load(&self, song: &Song) {
        self.playback.load(song, || Ok(song.clone())).expect("the song loads");
    }

    pub fn state(&self) -> PlaybackState {
        self.stage.view().state
    }

    pub fn pass_sec(&self, sec: f64) {
        for _ in 0..(sec * 50.0) as u32 {
            self.clock.pass_us(20_000);
            self.stage.pass();
        }
    }

    /// Counts down too.
    pub fn sing(&self) {
        self.stage.play();
        self.pass_sec(4.0);
        assert_eq!(self.state(), PlaybackState::Playing);
    }

    pub fn has_video(&self) -> bool {
        let sent = self.sent.lock().unwrap();
        sent.iter().rev().find_map(|m| if let GameMessage::Stage(stage) = m { Some(stage.has_video) } else { None }).unwrap()
    }

    pub fn stopped(&self) -> Vec<(String, Problem)> {
        let events = self.events.lock().unwrap();
        let stopped = events.iter().filter_map(|e| match e {
            PlaybackEvent::Stopped { title, problem } => Some((title.clone(), problem.clone())),
            _ => None,
        });
        stopped.collect()
    }

    /// Nothing is left of a song.
    pub fn assert_empty(&self) {
        assert_eq!(self.state(), PlaybackState::Idle);
        assert_eq!(self.playback.song(), None);
        assert!(!self.playback.view().is_loading);
        assert_eq!(self.factory.names(), Vec::<String>::new());
    }
}
