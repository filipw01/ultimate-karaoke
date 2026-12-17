//! A song sung from recordings, with a clock of its own: the same recordings give the same messages and the same score
//! every time, and a whole song takes a moment. Everything but the devices is what the party uses.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use uk_audio::mics::{GATE_BLOCK, MicPipeline};
use uk_core::displays::DisplayId;
use uk_core::game::{Difficulty, Singer};
use uk_core::playback::{GameClock, PlaybackState};
use uk_core::players::{MicBinding, MicChannelSide, PlayerConfig, mic_activity};
use uk_core::screens::{GameMessage, MicReading, ScreenSettings};
use uk_core::songs::Song;

use crate::ports::{Microphones, SongPlayer};
use crate::stage::{PASS, Stage};
use crate::{Answer, RECOGNITION_MS, lock};

/// A clock that only moves when it is told to.
#[derive(Clone, Default)]
pub struct VirtualClock(Arc<AtomicU64>);

impl VirtualClock {
    pub fn now_sec(&self) -> f64 {
        self.0.load(Relaxed) as f64 / 1e6
    }

    pub fn pass_us(&self, us: u64) {
        self.0.fetch_add(us, Relaxed);
    }
}

/// A song without sound.
pub struct SilentPlayer {
    clock: VirtualClock,
    length_sec: Option<f64>,
    run: Mutex<Run>,
}

#[derive(Clone, Copy)]
struct Run {
    position_sec: f64,
    since_sec: f64,
    speed: f64,
    running: bool,
}

impl Run {
    fn at(&self, now_sec: f64) -> f64 {
        self.position_sec + if self.running { (now_sec - self.since_sec) * self.speed } else { 0.0 }
    }
}

impl SilentPlayer {
    pub fn new(clock: VirtualClock, length_sec: Option<f64>) -> Self {
        Self { clock, length_sec, run: Mutex::new(Run { position_sec: 0.0, since_sec: 0.0, speed: 1.0, running: false }) }
    }

    fn change(&self, change: impl FnOnce(&mut Run)) {
        let mut run = lock(&self.run);
        let now_sec = self.clock.now_sec();
        (run.position_sec, run.since_sec) = (run.at(now_sec), now_sec);
        change(&mut run);
    }
}

impl GameClock for SilentPlayer {
    fn position_sec(&self) -> f64 {
        lock(&self.run).at(self.clock.now_sec())
    }

    fn is_running(&self) -> bool {
        lock(&self.run).running
    }

    fn speed(&self) -> f64 {
        lock(&self.run).speed
    }
}

impl SongPlayer for SilentPlayer {
    fn play(&self) {
        self.change(|run| run.running = true);
    }

    fn pause(&self) {
        self.change(|run| run.running = false);
    }

    fn set_speed(&self, speed: f64) {
        self.change(|run| run.speed = speed);
    }

    fn seek(&self, sec: f64) {
        self.change(|run| run.position_sec = sec);
    }

    fn rewind(&self) -> Result<(), String> {
        self.seek(0.0);
        Ok(())
    }

    fn length_sec(&self) -> Option<f64> {
        self.length_sec
    }
}

/// What a microphone hears from the moment the song starts: one channel.
#[derive(Debug, Clone, PartialEq)]
pub struct Recording {
    pub rate: u32,
    pub samples: Vec<f32>,
}

/// Microphones that hear recordings. The pitch is read at the same places of a recording every time, so it does not depend
/// on when it is asked for.
pub struct RecordedMics {
    clock: VirtualClock,
    players: Vec<PlayerConfig>,
    recordings: BTreeMap<i32, Recording>,
    mic_delay_ms: f64,
    open: Mutex<Vec<OpenMic>>,
}

struct OpenMic {
    pipeline: MicPipeline,
    threshold: f64,
    since_sec: f64,
    /// Samples given to the pipeline.
    given: usize,
    heard: Option<MicReading>,
}

/// The pitch is read every 30 ms, about as often as from a real microphone.
const READ_EVERY: usize = GATE_BLOCK * 3;

impl RecordedMics {
    /// `mic_delay_ms`: how late a note in the recordings is recognised, for all of them. With a recording that begins
    /// exactly with the song that is the pitch analysis alone ([`RECOGNITION_MS`](crate::RECOGNITION_MS)).
    pub fn new(clock: VirtualClock, recordings: BTreeMap<i32, Recording>, mic_delay_ms: f64) -> Self {
        let mut players: Vec<PlayerConfig> = (1..=PlayerConfig::MAX_PLAYERS).map(PlayerConfig::new).collect();
        for player in players.iter_mut().filter(|p| recordings.contains_key(&p.id)) {
            player.mic = Some(MicBinding::new(format!("recording {}", player.id), MicChannelSide::Mono));
            player.input_gain = 1.0;
        }
        Self { clock, players, recordings, mic_delay_ms, open: Mutex::default() }
    }

    /// For all of them.
    pub fn with_difficulty(mut self, difficulty: Difficulty) -> Self {
        self.players.iter_mut().for_each(|p| p.difficulty = Some(difficulty));
        self
    }
}

impl Microphones for RecordedMics {
    fn players(&self) -> Vec<PlayerConfig> {
        self.players.clone()
    }

    fn mic_delay_ms(&self, _: i32) -> f64 {
        self.mic_delay_ms
    }

    fn output_latency_ms(&self) -> f64 {
        0.0
    }

    fn start(&self, player_ids: &[i32]) {
        let since_sec = self.clock.now_sec();
        let open = |player: &PlayerConfig| {
            let recording = self.recordings.get(&player.id)?;
            let pipeline = MicPipeline::new(player.id, MicChannelSide::Mono, f64::from(recording.rate));
            pipeline.input().set_input_gain(player.input_gain);
            pipeline.input().set_threshold(player.threshold);
            Some(OpenMic { pipeline, threshold: player.threshold, since_sec, given: 0, heard: None })
        };
        *lock(&self.open) = self.players.iter().filter(|p| player_ids.contains(&p.id)).filter_map(open).collect();
    }

    fn read(&self, readings: &mut Vec<MicReading>) {
        let now_sec = self.clock.now_sec();
        readings.clear();
        for mic in lock(&self.open).iter_mut() {
            let Some(recording) = self.recordings.get(&mic.pipeline.input().player_id()) else {
                continue;
            };
            mic.hear(recording, ((now_sec - mic.since_sec) * f64::from(recording.rate)) as usize);
            readings.extend(mic.heard);
        }
    }

    fn stop(&self) {
        lock(&self.open).clear();
    }
}

impl OpenMic {
    /// Up to this sample. After the recording there is silence.
    fn hear(&mut self, recording: &Recording, until: usize) {
        let mut scratch = [0f32; GATE_BLOCK];
        let mut block = [0f32; GATE_BLOCK];
        while self.given + GATE_BLOCK <= until {
            let rest = recording.samples.get(self.given..).unwrap_or_default();
            block.fill(0.0);
            block.iter_mut().zip(rest).for_each(|(to, s)| *to = *s);
            self.pipeline.input().process(&block, GATE_BLOCK, 1, &mut scratch);
            self.given += GATE_BLOCK;
            if self.given.is_multiple_of(READ_EVERY) {
                let sample = self.pipeline.analyze_at(self.given as i64);
                let level = mic_activity::level(sample.level_rms, self.threshold);
                self.heard = Some(MicReading { player_id: sample.player_id, midi_note: sample.midi_note, level });
            }
        }
    }
}

/// What a display was told, and when.
#[derive(Debug, Clone, PartialEq)]
pub struct Told {
    pub at_sec: f64,
    pub display: DisplayId,
    pub message: GameMessage,
}

/// Sings `song` from its countdown to the scores, everyone on Display 1. `length_sec`: the song's, if it has no `#END`.
pub fn sing(
    song: Song,
    length_sec: Option<f64>,
    singers: Vec<Singer>,
    recordings: BTreeMap<i32, Recording>,
    difficulty: Difficulty,
) -> Answer<Vec<Told>> {
    let clock = VirtualClock::default();
    let told: Arc<Mutex<Vec<Told>>> = Arc::default();
    let (note, at) = (told.clone(), clock.clone());
    let send = move |display, message: &GameMessage| {
        lock(&note).push(Told { at_sec: at.now_sec(), display, message: message.clone() });
    };
    let ids = singers.iter().map(|s| s.player_id).collect();
    let mics = Arc::new(RecordedMics::new(clock.clone(), recordings, RECOGNITION_MS).with_difficulty(difficulty));
    let now = clock.clone();
    let settings = ScreenSettings::default();
    let stage = Stage::new(mics, settings, move || now.now_sec(), Box::new(send), |_| {});
    stage.set_assignments(vec![(DisplayId::Beamer1, ids)]);
    stage.open_display(DisplayId::Beamer1);
    stage.set_singers(singers);
    stage.load(song, Arc::new(SilentPlayer::new(clock.clone(), length_sec)))?;
    stage.play();
    while stage.view().state != PlaybackState::Score {
        clock.pass_us(PASS.as_micros() as u64);
        stage.pass();
    }
    drop(stage);
    let told = std::mem::take(&mut *lock(&told));
    Ok(told)
}
