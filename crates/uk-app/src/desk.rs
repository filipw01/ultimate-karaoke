//! The microphones and the outputs: who sings into which, what is played where, calibration and the test
//! sync, and how all of it is kept.
//!
//! One state behind one lock. Whatever changes it says so with a [`DeskEvent`]. What the drivers report from their threads waits in an inbox for [`AudioDesk::pump`].

mod check;
mod phones;
mod room;
mod view;

pub use phones::PhoneSeat;
use phones::Seats;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, Weak};
use std::thread;
use std::time::Duration;

use uk_audio::mics::{DeviceWatch, MicEngine, MicEvent, MicPace, MicSlot, PitchSample, VoiceEvent, Voices, offered_inputs};
use uk_audio::monitor::{FirstClick, LatencyTest, MonitorMixer, SyncClicks};
use uk_audio::phones::is_phone;
use uk_audio::{AudioBackend, AudioError, AudioLine, InputAccess, OutputOptions};
use uk_core::game::Difficulty;
use uk_core::localization::text;
use uk_core::players::mic_presence::{self, DeviceChange};
use uk_core::players::{MicBinding, PlayerConfig, QuietMicWatch, input_gain_scale, mic_activity};
use uk_core::screens::{MicReading, SyncTest};
use uk_core::timing::latency_model::{self, MicDelay, SYNC_PERIOD_SEC};
use uk_store::JsonSettingsStore;
use uk_store::documents::{AppDocument, Document, OutputsDocument, PlayersDocument};

use crate::outputs::{News, Outputs};
use crate::ports::{Channel, Microphones, Speakers};
use crate::{Answer, Listener, Notice, NoticeAction, Said, lock};

pub use view::{
    AudioInputView, AudioOutputView, AudioView, CalibrationStep, CalibrationView, ChosenOutput, Meter, Mic, MicOption,
    PlayerView, QuietMicHint, Side,
};

/// How often the meters move while a microphone is open.
const METER_PERIOD: Duration = Duration::from_millis(50);
/// How often the speakers are looked at.
const SPEAKERS_PERIOD: Duration = Duration::from_secs(3);

/// The gate's range in the settings.
pub const GATE_DB: std::ops::RangeInclusive<f64> = -70.0..=-20.0;

#[derive(Debug, Clone, PartialEq)]
pub enum DeskEvent {
    /// Ask for the [`view`](AudioDesk::view) again.
    Changed,
    /// About 20 times a second while a microphone is open.
    Meters(Vec<Meter>),
    Notice(Notice),
    /// A player got or lost a microphone, or something of theirs changed that the singers' screens show or the scorer uses.
    PlayersChanged,
    /// The game's speaker was unplugged: a song has to stop.
    GameOutputLost(String),
    /// For the singers' screens.
    SyncTest(Option<SyncTest>),
    /// A voice in a microphone, or its end, while the desk [listens](AudioDesk::set_listening) between songs.
    Voice(VoiceEvent),
}

/// What drivers and other threads report.
enum Inbox {
    /// Gone or back, and of which engine: one that is closed by now has nothing to say.
    MicChanged {
        engine: u64,
        change: DeviceChange,
    },
    InputsChanged(DeviceChange),
    Voice {
        engine: u64,
        event: VoiceEvent,
    },
    /// A microphone or the sync test was started: there is something to look at often.
    Wake,
}

pub struct AudioDesk {
    inner: Arc<Inner>,
    /// Read by the thread of [`run`](Self::run), or by [`pump`](Self::pump).
    inbox: Arc<Mutex<Receiver<Inbox>>>,
}

struct Inner {
    backend: Arc<dyn AudioBackend>,
    speakers: Arc<dyn Speakers>,
    store: JsonSettingsStore,
    /// Locked around every change, so that the events come in the order of the changes.
    events: Mutex<Listener<DeskEvent>>,
    inbox: Sender<Inbox>,
    state: Mutex<State>,
    /// What the pass of the stage reads 60 times a second, without the state's lock.
    heard: Arc<Mutex<Heard>>,
    /// Whose voice is in which microphone, between songs. Fed on the analysis thread.
    voices: Arc<Mutex<VoiceTap>>,
    output_latency_ms: AtomicU64,
    stop_calibration: AtomicBool,
}

#[derive(Default)]
struct VoiceTap {
    on: bool,
    voices: Voices,
}

#[derive(Default)]
struct Heard {
    samples: Vec<PitchSample>,
    thresholds: Vec<(i32, f64)>,
    /// The singers' places that are phones.
    phones: Vec<PhoneSeat>,
}

struct State {
    players: Vec<PlayerConfig>,
    outputs: Outputs,
    /// Inputs plugged in.
    present: HashSet<String>,
    /// The places that are phones.
    seats: Seats,
    watch: Option<DeviceWatch>,
    mics: Option<MicEngine>,
    /// Counts the engines opened.
    engine: u64,
    /// The microphones are a song's, and heard as the host mixes them.
    in_song: bool,
    /// Players whose microphone is being tried out.
    tested: BTreeSet<i32>,
    audition: bool,
    heard_id: Option<i32>,
    voices_gain: f64,
    off_tonight: BTreeSet<i32>,
    open_slots: Vec<i32>,
    /// The microphones that are open now, or should be, by player.
    asked: HashMap<i32, MicBinding>,
    /// Whether a player's microphone opened when it was last asked, and which it was.
    answered: HashMap<i32, (MicBinding, bool)>,
    /// The app wants every usable microphone open between songs, to hear who holds one (D22).
    listening: bool,
    /// The players whose microphones are open for that; empty: the open ones (if any) are a song's or a test's.
    listened: Vec<i32>,
    monitor: MonitorMixer,
    /// Of the open microphones: who is scored and not heard.
    quiet: HashMap<i32, QuietMicWatch>,
    /// What is wrong with the test, for the panel.
    status: String,
    calibration: Option<CalibrationView>,
    check: Option<check::Draft>,
    sync: Option<RunningSync>,
    /// A song runs, counting down included: no test sync, no announcements.
    song_runs: bool,
    revision: u32,
    events: Vec<DeskEvent>,
}

struct RunningSync {
    _line: Box<dyn AudioLine>,
    first_click: FirstClick,
    output_key: String,
    told: SyncTest,
}

impl AudioDesk {
    /// Reads the settings, opens nothing and starts no thread: [`run`](Self::run) does. `events` must return at once and
    /// not call the desk.
    pub fn new(
        backend: Arc<dyn AudioBackend>,
        speakers: Arc<dyn Speakers>,
        store: JsonSettingsStore,
        events: impl Fn(DeskEvent) + Send + 'static,
    ) -> Self {
        let (sender, inbox) = channel();
        let present = inputs_of(&*backend);
        let mut players = PlayersDocument::load(&store).players;
        if adopt_ids(&mut players, &*backend) {
            save_players(&store, &players);
        }
        let mut document = OutputsDocument::load(&store);
        let mut app = AppDocument::load(&store);
        let game_key = document.game.key();
        if document.adopt_lyrics_offset(&mut app, &game_key)
            && let Err(e) = document.save(&store).and_then(|()| app.save(&store))
        {
            log::warn!("The old lyrics offset could not be moved: {e}");
        }
        let state = State {
            players,
            outputs: Outputs::new(document),
            present,
            seats: Seats::default(),
            watch: None,
            mics: None,
            engine: 0,
            in_song: false,
            tested: BTreeSet::new(),
            audition: false,
            heard_id: None,
            voices_gain: 1.,
            off_tonight: BTreeSet::new(),
            open_slots: vec![],
            asked: HashMap::new(),
            answered: HashMap::new(),
            listening: false,
            listened: Vec::new(),
            monitor: MonitorMixer::new(backend.clone()),
            quiet: HashMap::new(),
            status: String::new(),
            calibration: None,
            check: None,
            sync: None,
            song_runs: false,
            revision: 0,
            events: vec![],
        };
        let inner = Inner {
            backend,
            speakers,
            store,
            events: Mutex::new(Box::new(events)),
            inbox: sender,
            output_latency_ms: AtomicU64::new(state.outputs.game_latency_ms().to_bits()),
            state: Mutex::new(state),
            heard: Arc::default(),
            voices: Arc::default(),
            stop_calibration: AtomicBool::new(false),
        };
        inner.route(Channel::Game);
        Self { inner: Arc::new(inner), inbox: Arc::new(Mutex::new(inbox)) }
    }

    /// Watches the devices and moves the meters, until this is dropped.
    pub fn run(&self) {
        let sender = self.inner.inbox.clone();
        let on_change = move |change| drop(sender.send(Inbox::InputsChanged(change)));
        let watch = DeviceWatch::start(self.inner.backend.clone(), DeviceWatch::INTERVAL, on_change);
        self.inner.state().watch = Some(watch);

        let (inner, inbox) = (Arc::downgrade(&self.inner), self.inbox.clone());
        spawn("audio desk", move || {
            loop {
                let Some(period) = inner.upgrade().map(|inner| inner.period()) else {
                    return;
                };
                match lock(&inbox).recv_timeout(period) {
                    Ok(first) => {
                        let Some(inner) = inner.upgrade() else { return };
                        inner.take(first);
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
                let Some(inner) = inner.upgrade() else { return };
                inner.tick();
            }
        });
        let inner = Arc::downgrade(&self.inner);
        spawn("speakers", move || {
            while let Some(desk) = Weak::upgrade(&inner) {
                desk.look_at_speakers();
                drop(desk);
                thread::sleep(SPEAKERS_PERIOD);
            }
        });
    }

    /// What the thread of [`run`](Self::run) does: deals with everything reported since, and reads the meters once.
    pub fn pump(&self) {
        let waiting: Vec<Inbox> = lock(&self.inbox).try_iter().collect();
        waiting.into_iter().for_each(|news| self.inner.take(news));
        self.inner.tick();
    }

    /// The same for the speakers. May take a second.
    pub fn look_at_speakers(&self) {
        self.inner.look_at_speakers();
    }

    /// Everything the panels show.
    pub fn view(&self) -> AudioView {
        let mut state = self.inner.state();
        state.revision += 1;
        state.view(&*self.inner.backend)
    }

    /// Once, when the page is there to show it: says whose microphone is not plugged in. They keep it.
    pub fn warn_missing_mics(&self) {
        self.inner.change(|state| {
            let everyone: Vec<i32> = state.players.iter().map(|p| p.id).collect();
            state.warn_missing(&everyone);
        });
    }

    // ── The players ─────────────────────────────────────────────────────

    /// One more slot, 5 to 8, once all there are have a microphone. The answer is its number. It is kept from its first change
    /// on.
    pub fn add_player(&self) -> Answer<i32> {
        self.inner.change(|state| {
            let id = state.next_player().ok_or_else(|| text::get("player.no_more", "There is room for eight microphones."))?;
            let at = state.players.iter().position(|p| p.id > id).unwrap_or(state.players.len());
            state.players.insert(at, PlayerConfig::new(id));
            state.say(DeskEvent::PlayersChanged);
            state.say(DeskEvent::Changed);
            Ok(id)
        })
    }

    /// A slot that was added goes with all that was set up. The first four stay, and nobody goes during a song.
    pub fn remove_player(&self, player_id: i32) -> Answer<()> {
        self.inner.change(|state| {
            state.player(player_id)?;
            if player_id <= PlayerConfig::ALWAYS_THERE && !state.seats.is_phone(player_id) {
                return Err(format!("player {player_id} is always there"));
            }
            if state.in_song || state.song_runs || state.calibration.as_ref().is_some_and(|c| c.running) {
                return Err(text::get("sync.not_while_song", "Not while a song is running"));
            }
            if state.seats.is_phone(player_id) {
                state.unseat(player_id);
            } else {
                let players: Vec<_> = state.players.iter().filter(|p| p.id != player_id).cloned().collect();
                state.seats.kept(&players).save(&self.inner.store).map_err(|e| e.to_string())?;
                state.players = players;
            }
            state.off_tonight.remove(&player_id);
            state.answered.remove(&player_id);
            state.calibration.take_if(|c| c.player_id == player_id);
            if state.tested.remove(&player_id) {
                state.apply_tests(&self.inner);
            }
            state.listen_again(&self.inner);
            state.say(DeskEvent::PlayersChanged);
            state.say(DeskEvent::Changed);
            Ok(())
        })
    }

    /// `None`: no microphone.
    pub fn set_mic(&self, player_id: i32, mic: Option<Mic>) -> Answer<()> {
        let mic: Option<MicBinding> = mic.map(Into::into);
        self.inner.change(|state| {
            if state.seats.is_phone(player_id) || mic.as_ref().is_some_and(|mic| is_phone(&mic.device_id)) {
                return Err(text::get("mic.phone_place", "A phone is in this place."));
            }
            let uses = |p: &&PlayerConfig| {
                p.id != player_id && p.mic.as_ref().zip(mic.as_ref()).is_some_and(|(a, b)| a.conflicts_with(b))
            };
            if let Some(user) = state.players.iter().find(uses) {
                let device = mic.as_ref().map(|m| m.device_id.as_str()).unwrap_or_default();
                return Err(text::format("audio_input.used_by", "{0} — used by {1}", &[device.into(), user.mic_label().into()]));
            }
            state.update(&self.inner, player_id, |p| p.mic = mic)?;
            // The slot number can stay the same while the device or channel changes.
            if !state.listened.is_empty() {
                state.close_mics(&self.inner);
            }
            if !state.tested.is_empty() {
                state.apply_tests(&self.inner);
            }
            state.listen_again(&self.inner);
            Ok(())
        })
    }

    pub fn set_active(&self, player_id: i32, active: bool) -> Answer<()> {
        self.inner.change(|state| {
            state.player(player_id)?;
            if active {
                state.off_tonight.remove(&player_id);
            } else {
                state.off_tonight.insert(player_id);
            }
            state.say(DeskEvent::Changed);
            state.say(DeskEvent::PlayersChanged);
            state.listen_again(&self.inner);
            Ok(())
        })
    }

    /// Who sings there: for the game and the score history. Blank: "Player 1" again.
    pub fn set_singer_name(&self, player_id: i32, name: &str) -> Answer<()> {
        self.inner.change(|state| state.update(&self.inner, player_id, |p| p.singer_name = PlayerConfig::clean_name(name)))
    }

    /// How exactly this player's pitch must match. Refused while a song runs.
    pub fn set_difficulty(&self, player_id: i32, difficulty: Difficulty) -> Answer<()> {
        self.inner.change(|state| {
            if state.song_runs {
                return Err(text::get("difficulty.locked", "Locked while a song runs — applies from the next song"));
            }
            state.update(&self.inner, player_id, |p| p.difficulty = Some(difficulty))
        })
    }

    /// −40 to 20, in steps of half a dB.
    pub fn set_input_gain_db(&self, player_id: i32, db: f64) -> Answer<()> {
        self.inner.change(|state| state.update(&self.inner, player_id, |p| p.input_gain = gain_of(db)))
    }

    pub fn set_gate_db(&self, player_id: i32, db: f64) -> Answer<()> {
        self.inner.change(|state| state.update(&self.inner, player_id, |p| p.threshold = threshold_of(db)))
    }

    /// 0 to 1: how loud they hear themselves.
    pub fn set_mix_gain(&self, player_id: i32, gain: f64) -> Answer<()> {
        self.inner.change(|state| state.update(&self.inner, player_id, |p| *p = p.clone().with_mix(mix_of(gain))))
    }

    /// Only during songs; the score does not change.
    pub fn set_mix_muted(&self, player_id: i32, muted: bool) -> Answer<()> {
        self.inner.change(|state| state.update(&self.inner, player_id, |p| p.mix_muted = muted))
    }

    /// Opens exactly these players' microphones to try them out; they are heard on the game's output. None: closes them.
    /// Refused while a song runs.
    pub fn test_mics(&self, player_ids: &[i32]) {
        self.testing(player_ids, false);
    }

    pub fn testing(&self, player_ids: &[i32], audition: bool) {
        self.inner.change(|state| {
            if state.in_song || state.song_runs && !player_ids.is_empty() {
                return;
            }
            // Leaving Settings during a check must not reopen its tests when the last tone ends.
            if state.calibration.as_ref().is_some_and(|c| c.running) {
                if player_ids.is_empty() {
                    state.tested.clear();
                    state.audition = false;
                    state.heard_id = None;
                }
                return;
            }
            state.tested = player_ids.iter().copied().collect();
            state.audition = audition;
            state.heard_id = state.heard_id.filter(|id| audition && state.tested.contains(id));
            state.apply_tests(&self.inner);
        });
    }

    pub fn stop_tests(&self) {
        self.test_mics(&[]);
    }

    /// Reads the device list again. Plugging in is noticed by itself; this does it now.
    pub fn refresh_devices(&self) -> Answer<()> {
        if !self.inner.backend.refresh_devices() {
            return Err(text::get("audio_input.stop_test_first", "Stop the mic test before refreshing devices"));
        }
        self.inner.change(|state| {
            let now = inputs_of(&*self.inner.backend);
            let change = mic_presence::diff(&state.present, &now);
            state.inputs_changed(&self.inner, &change);
            state.say(DeskEvent::Changed);
        });
        Ok(())
    }

    // ── Calibration ─────────────────────────────────────────────────────

    /// Plays five tones on the game's output and listens for them with this player's microphone: about ten seconds. The
    /// view shows how it goes.
    pub fn calibrate(&self, player_id: i32) -> Answer<()> {
        self.calibrate_with(player_id, LatencyTest::default())
    }

    /// The same with other tones; the player's own gain is used.
    pub fn calibrate_with(&self, player_id: i32, test: LatencyTest) -> Answer<()> {
        self.inner.stop_calibration.store(false, Relaxed);
        self.calibrate_one(player_id, test, None, None)
    }

    /// Every microphone that is plugged in and not switched off, one after the other: about ten seconds each. One that fails
    /// does not hold up the others; the answer says which did.
    pub fn calibrate_all(&self) -> Answer<()> {
        self.calibrate_all_with(LatencyTest::default())
    }

    pub fn calibrate_all_with(&self, test: LatencyTest) -> Answer<()> {
        self.inner.stop_calibration.store(false, Relaxed);
        let players: Vec<PlayerConfig> = {
            let state = self.inner.state();
            let is_there = |p: &&PlayerConfig| {
                !state.off_tonight.contains(&p.id) && p.mic.as_ref().is_some_and(|mic| self.connected_input(&mic.device_id))
            };
            state.players.iter().filter(is_there).cloned().collect()
        };
        let mut failed: Vec<String> = vec![];
        for (at, player) in (1..).zip(&players) {
            let step = CalibrationStep { at, of: players.len() as u32 };
            if let Err(why) = self.calibrate_one(player.id, test.clone(), Some(step), None) {
                failed.push(format!("{}: {why}", player.mic_label()));
            }
            if self.inner.stop_calibration.load(Relaxed) {
                return Ok(());
            }
        }
        if failed.is_empty() { Ok(()) } else { Err(failed.join("\n")) }
    }

    fn calibrate_one(
        &self,
        player_id: i32,
        test: LatencyTest,
        step: Option<CalibrationStep>,
        preview: Option<(u32, f64)>,
    ) -> Answer<()> {
        let inner = &self.inner;
        let (player, output, key) = inner.change(|state| {
            let mut player = state.player(player_id)?.clone();
            if state.in_song || state.song_runs || state.calibration.as_ref().is_some_and(|c| c.running) {
                return Err(text::get("sync.not_while_song", "Not while a song is running"));
            }
            if player.mic.is_none() {
                return Err(text::get("audio_input.bind_mic_first", "Bind a mic to calibrate"));
            }
            let output = state.outputs.game_device(&*inner.backend).ok_or_else(output_missing)?;
            if let Some((token, db)) = preview {
                state.start_preview(token, player_id)?;
                player.input_gain = gain_of(db);
                inner.stop_calibration.store(false, Relaxed);
            }
            state.close_mics(inner);
            state.stop_sync();
            state.calibration = Some(CalibrationView { step, ..CalibrationView::started(&player) });
            state.say(DeskEvent::Changed);
            Ok((player, output, state.outputs.game_key().to_owned()))
        })?;

        let Some(mic) = &player.mic else {
            return Ok(());
        };
        let test = LatencyTest { input_gain: player.input_gain, ..test };
        let progress = |ms| {
            inner.change(|state| {
                if let Some(calibration) = &mut state.calibration {
                    calibration.heard(&player, ms);
                }
                state.say(DeskEvent::Changed);
            });
        };
        let result = test.run(&*inner.backend, &output, mic, &inner.stop_calibration, progress);
        inner.change(|state| {
            let answer = match result {
                Ok(result) => {
                    // As if it came from the device itself: next time it may.
                    let later_ms = inner.backend.later_ms(&mic.device_id);
                    let total_ms = (result.median_ms - later_ms).round();
                    if let Some((token, _)) = preview {
                        state.finish_preview(token, &key, total_ms)
                    } else {
                        state.update(inner, player_id, |p| *p = p.clone().with_calibration(&key, total_ms)).map(|()| {
                            let delay =
                                state.player(player_id).map(|p| state.mic_delay(&*inner.backend, p).ms).unwrap_or_default();
                            state.calibration = Some(CalibrationView { step, ..CalibrationView::done(&player, &result, delay) });
                        })
                    }
                }
                Err(AudioError::Cancelled) => {
                    state.calibration = None;
                    Ok(())
                }
                Err(e) => {
                    if matches!(e, AudioError::NotResponding(_)) {
                        state.warn_not_responding(&[player_id]);
                    }
                    Err(e.to_string())
                }
            };
            if preview.is_some() {
                state.calibration = None;
                if let Some(check) = &mut state.check {
                    check.measuring = false;
                }
            } else if let Err(message) = &answer {
                state.calibration = Some(CalibrationView { step, ..CalibrationView::failed(player_id, message.clone()) });
            }
            if !state.in_song {
                if !state.song_runs {
                    state.apply_tests(inner);
                } else {
                    state.say(DeskEvent::Changed);
                }
            }
            answer
        })
    }

    pub fn stop_calibration(&self) {
        self.inner.stop_calibration.store(true, Relaxed);
    }

    // ── The outputs ─────────────────────────────────────────────────────

    /// `key`: of one of the view's options.
    pub fn choose_output(&self, channel: Channel, key: &str) -> Answer<()> {
        self.inner.change(|state| {
            let news = state.outputs.choose(channel, key, &*self.inner.backend).ok_or_else(output_missing)?;
            state.follow_outputs(&self.inner, news)
        })
    }

    /// 0 to 1.
    pub fn set_volume(&self, channel: Channel, gain: f64) -> Answer<()> {
        self.inner.change(|state| {
            state.outputs.set_gain(channel, gain);
            state.follow_outputs(&self.inner, News { route: vec![channel], ..News::default() })
        })
    }

    /// How much later the audience hears the game's output: what the lyrics are shifted by.
    pub fn set_latency_ms(&self, ms: f64) -> Answer<()> {
        self.inner.change(|state| {
            state.outputs.set_game_latency_ms(ms);
            state.follow_outputs(&self.inner, News::default())
        })
    }

    /// Clicks on the game's output and flashes in the game view, to set the latency by.
    pub fn start_sync_test(&self) -> Answer<()> {
        self.inner.change(|state| {
            if let Some(why) = state.sync_blocker() {
                return Err(why);
            }
            state.start_sync(&self.inner)
        })
    }

    pub fn stop_sync_test(&self) {
        self.inner.change(State::stop_sync);
    }

    // ── What the stage tells ────────────────────────────────────────────

    /// From the countdown to its end: no sync test then.
    pub fn set_song_runs(&self, song_runs: bool) {
        self.inner.change(|state| {
            if std::mem::replace(&mut state.song_runs, song_runs) == song_runs {
                return;
            }
            if song_runs {
                state.end_check(&self.inner);
                state.stop_sync();
            }
            state.listen_again(&self.inner);
            state.say(DeskEvent::Changed);
        });
    }

    // ── Between songs ───────────────────────────────────────────────────

    /// Keeps every usable microphone open between songs, without the monitor, and tells the voices in them
    /// ([`DeskEvent::Voice`]). A song, a test or a calibration has the microphones meanwhile; afterwards they are open
    /// again.
    pub fn set_listening(&self, listening: bool) {
        self.inner.change(|state| {
            state.listening = listening;
            state.listen_again(&self.inner);
        });
    }

    // ── Phones ──────────────────────────────────────────────────────────

    /// A phone came or went: the same as the device watch would say, at once.
    pub fn phones_changed(&self) {
        let now: HashSet<String> = self.inner.backend.devices().into_iter().map(|d| d.id).filter(|id| is_phone(id)).collect();
        self.inner.change(|state| {
            let had: HashSet<String> = state.present.iter().filter(|id| is_phone(id)).cloned().collect();
            let change =
                DeviceChange { added: now.difference(&had).cloned().collect(), removed: had.difference(&now).cloned().collect() };
            if let Some(watch) = &state.watch {
                change.removed.iter().for_each(|id| watch.lost(id));
            }
            if !change.is_empty() {
                state.inputs_changed_now(&self.inner, &change);
            }
        });
    }

    /// The places that are phones now.
    pub fn phone_seats(&self) -> Vec<PhoneSeat> {
        self.inner.state().seats.all()
    }

    /// The place of the phone with this device id, and whether it could still get one.
    pub fn phone_place(&self, device_id: &str) -> (Option<i32>, bool) {
        let state = self.inner.state();
        (state.place_of_phone(device_id), state.has_place_for_a_phone())
    }

    /// Whether this place's microphone is being tried or calibrated now.
    pub fn is_checked(&self, player_id: i32) -> bool {
        let state = self.inner.state();
        let calibrating = state.calibration.as_ref().is_some_and(|c| c.running && c.player_id == player_id);
        calibrating || state.tested.contains(&player_id)
    }

    /// Whose phone it is, for what the TV calls it.
    pub fn call_phone(&self, device_id: &str, owner: Option<&str>) {
        self.inner.change(|state| state.call_phone(device_id, owner));
    }

    /// It is no microphone any more: its place is what it was.
    pub fn forget_phone(&self, device_id: &str) {
        self.inner.change(|state| {
            let Some(id) = state.place_of_phone(device_id) else { return };
            if !state.listened.is_empty() {
                state.close_mics(&self.inner);
            }
            state.unseat(id);
            state.present.remove(device_id);
            if !state.tested.is_empty() {
                state.apply_tests(&self.inner);
            }
            state.listen_again(&self.inner);
        });
    }

    /// Forgets what the microphones heard: the room got louder or quieter (other music, a preview).
    pub fn reset_voices(&self) {
        lock(&self.inner.voices).voices.reset();
    }

    /// The party gets actual open slots. The stored number of players has no bearing on the evening.
    pub fn floor_players(&self) -> Vec<PlayerConfig> {
        let state = self.inner.state();
        let mut players = state.players.clone();
        for player in &mut players {
            player.active = state.open_slots.contains(&player.id);
        }
        players
    }

    /// Connected and switched on, whatever page the TV shows; without receivers the engine is still waiting for.
    pub fn usable_mics(&self) -> Vec<i32> {
        self.inner.state().open_slots.clone()
    }

    // ── For the editor ──────────────────────────────────────────────────

    /// The game's PortAudio output and its first channel.
    pub fn game_output(&self) -> Option<(String, usize)> {
        let state = self.inner.state();
        let device = state.outputs.game_device(&*self.inner.backend)?;
        Some((device, state.outputs.routed(Channel::Game).channel_offset.max(0) as usize))
    }

    pub(crate) fn mic_options(&self) -> Vec<MicOption> {
        view::mic_options(&*self.inner.backend)
    }

    pub(crate) fn default_input(&self) -> Option<String> {
        self.inner.backend.devices().into_iter().find(|d| d.is_default_input).map(|d| d.id)
    }

    /// From the sound leaving the app to a note sung with it being recognised: as it was measured for a player with this
    /// microphone, or an estimate.
    pub fn round_trip_ms(&self, mic: &MicBinding) -> f64 {
        let state = self.inner.state();
        let delay =
            state.players.iter().find(|p| p.mic.as_ref() == Some(mic)).map(|p| state.mic_delay(&*self.inner.backend, p).ms);
        let latency_ms = state.outputs.game_latency_ms();
        let delay = delay.unwrap_or_else(|| {
            let later_ms = self.inner.backend.later_ms(&mic.device_id);
            latency_model::mic_delay(None, latency_ms, state.outputs.game_kind()).ms + later_ms
        });
        delay + latency_ms
    }
}

impl Microphones for AudioDesk {
    fn players(&self) -> Vec<PlayerConfig> {
        self.inner.state().players.clone()
    }

    fn mic_delay_ms(&self, player_id: i32) -> f64 {
        let state = self.inner.state();
        state.player(player_id).map(|p| state.mic_delay(&*self.inner.backend, p).ms).unwrap_or_default()
    }

    fn output_latency_ms(&self) -> f64 {
        f64::from_bits(self.inner.output_latency_ms.load(Relaxed))
    }

    fn start(&self, player_ids: &[i32]) {
        self.inner.change(|state| {
            state.tested.clear();
            state.stop_sync();
            state.close_mics(&self.inner);
            state.end_check(&self.inner);
            state.in_song = true;
            if !player_ids.is_empty() {
                state.open_mics(&self.inner, player_ids);
                state.warn_missing(player_ids);
                state.start_monitor(&self.inner);
            }
            state.say(DeskEvent::Changed);
        });
    }

    fn silent(&self) -> Vec<i32> {
        let phones = lock(&self.inner.heard).phones.clone();
        let is_silent = |seat: &PhoneSeat| self.inner.backend.is_silent(&seat.device_id);
        phones.into_iter().filter(is_silent).map(|seat| seat.player_id).collect()
    }

    fn read(&self, readings: &mut Vec<MicReading>) {
        let heard = lock(&self.inner.heard);
        readings.clear();
        readings.extend(heard.samples.iter().map(|sample| {
            let gate = heard.thresholds.iter().find(|(id, _)| *id == sample.player_id).map_or(0.0, |(_, gate)| *gate);
            let level = mic_activity::level(sample.level_rms, gate);
            MicReading { player_id: sample.player_id, midi_note: sample.midi_note, level }
        }));
    }

    fn pace(&self) -> MicPace {
        self.inner.state().mics.as_ref().map(MicEngine::pace).unwrap_or_default()
    }

    fn stop(&self) {
        self.inner.change(|state| {
            state.close_mics(&self.inner);
            state.listen_again(&self.inner);
            state.say(DeskEvent::Changed);
        });
    }
}

impl Inner {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        lock(&self.state)
    }

    /// Changes the state, then says what happened.
    fn change<T>(&self, change: impl FnOnce(&mut State) -> T) -> T {
        let events = lock(&self.events);
        let mut state = self.state();
        let answer = change(&mut state);
        state.note_answers();
        // Keep the plan through countdown and playback, when only the selected inputs are opened.
        if !state.song_runs && !state.in_song {
            let open: Vec<_> = state.players.iter().filter(|p| state.is_usable(p)).map(|p| p.id).collect();
            if state.open_slots != open {
                state.open_slots = open;
                state.say(DeskEvent::PlayersChanged);
                state.say(DeskEvent::Changed);
            }
        }
        self.output_latency_ms.store(state.outputs.game_latency_ms().to_bits(), Relaxed);
        let mut said: Vec<DeskEvent> = vec![];
        for event in state.events.drain(..) {
            // Once is enough.
            if event != DeskEvent::Changed || !said.contains(&event) {
                said.push(event);
            }
        }
        drop(state);
        said.into_iter().for_each(&**events);
        answer
    }

    fn route(&self, channel: Channel) {
        let output = self.state().outputs.routed(channel);
        self.speakers.route(channel, &output);
    }

    fn period(&self) -> Duration {
        let state = self.state();
        let busy = state.mics.is_some() || state.sync.is_some();
        if busy { METER_PERIOD } else { Duration::from_secs(3600) }
    }

    fn take(&self, news: Inbox) {
        self.change(|state| match news {
            Inbox::Wake => {}
            Inbox::InputsChanged(change) => state.inputs_changed_now(self, &change),
            Inbox::MicChanged { engine, change } if engine == state.engine => {
                if let Some(watch) = &state.watch {
                    change.removed.iter().for_each(|id| watch.lost(id));
                }
                state.inputs_changed(self, &change);
            }
            Inbox::Voice { engine, event } if engine == state.engine => state.say(DeskEvent::Voice(event)),
            Inbox::MicChanged { .. } | Inbox::Voice { .. } => {}
        });
    }

    fn tick(&self) {
        self.change(|state| {
            let meters = state.meters(&lock(&self.heard).samples);
            if !meters.is_empty() {
                state.say(DeskEvent::Meters(meters));
            }
            state.follow_sync();
        });
    }

    fn look_at_speakers(&self) {
        let Some(speakers) = self.speakers.list() else {
            return;
        };
        let devices = self.backend.devices();
        let default = devices.iter().find(|d| d.is_default_output);
        let by_name = default.and_then(|d| speakers.iter().find(|s| s.name == d.name)).map(|s| s.id.clone());
        let system_default = [self.speakers.system_default(), by_name];
        self.change(|state| {
            let before = state.outputs.document().clone();
            let news = state.outputs.look(speakers, system_default);
            if news != News::default() || *state.outputs.document() != before {
                // The error is in the log; nobody asked for anything.
                let _ = state.follow_outputs(self, news);
            }
        });
    }
}

impl State {
    fn say(&mut self, event: DeskEvent) {
        self.events.push(event);
    }

    fn tell(&mut self, notice: Notice) {
        self.say(DeskEvent::Notice(notice));
    }

    fn player(&self, player_id: i32) -> Answer<&PlayerConfig> {
        self.players.iter().find(|p| p.id == player_id).ok_or_else(|| format!("there is no player {player_id}"))
    }

    /// The lowest number that is free, once every slot has a microphone.
    fn next_player(&self) -> Option<i32> {
        let is_free = |id: &i32| self.players.iter().all(|p| p.id != *id);
        (1..=PlayerConfig::MAX_PLAYERS).find(is_free).filter(|_| self.players.iter().all(|p| p.mic.is_some()))
    }

    /// Changes a player, saves, and applies what needs no new stream.
    fn update(&mut self, inner: &Inner, player_id: i32, change: impl FnOnce(&mut PlayerConfig)) -> Answer<()> {
        self.player(player_id)?;
        let mut players = self.players.clone();
        players.iter_mut().filter(|p| p.id == player_id).take(1).for_each(change_once(change));
        if players == self.players {
            return Ok(());
        }
        self.seats.kept(&players).save(&inner.store).map_err(|e| e.to_string())?;
        self.keep_phones(inner, &players)?;
        self.players = players;
        self.apply_mix(inner);
        self.say(DeskEvent::PlayersChanged);
        self.say(DeskEvent::Changed);
        Ok(())
    }

    /// How late a player's microphone is on the game's output, the way it comes to us now.
    fn mic_delay(&self, backend: &dyn AudioBackend, player: &PlayerConfig) -> MicDelay {
        let delay = self.outputs.mic_delay(player);
        let later_ms = player.mic.as_ref().map_or(0.0, |mic| backend.later_ms(&mic.device_id));
        MicDelay { ms: delay.ms + later_ms, ..delay }
    }

    // ── Open microphones ────────────────────────────────────────────────

    fn open_mics(&mut self, inner: &Inner, player_ids: &[i32]) {
        let slots: Vec<MicSlot> = self.players.iter().filter(|p| player_ids.contains(&p.id)).filter_map(slot_of).collect();
        self.engine += 1;
        let seats = self.seats.all().into_iter();
        lock(&inner.heard).phones = seats.filter(|seat| player_ids.contains(&seat.player_id)).collect();
        let asked = self.players.iter().filter(|p| player_ids.contains(&p.id));
        self.asked = asked.filter_map(|p| Some((p.id, p.mic.clone()?))).collect();
        let (engine, sender, heard, voices) = (self.engine, inner.inbox.clone(), inner.heard.clone(), inner.voices.clone());
        let mics = MicEngine::start(inner.backend.clone(), &slots, move |event| {
            let change = match event {
                MicEvent::Analyzed(samples) => {
                    let mut tap = lock(&voices);
                    if tap.on {
                        for event in tap.voices.push(&samples) {
                            let _ = sender.send(Inbox::Voice { engine, event });
                        }
                    }
                    drop(tap);
                    lock(&heard).samples = samples;
                    return;
                }
                MicEvent::DeviceLost(id) => DeviceChange { removed: vec![id], ..DeviceChange::default() },
                MicEvent::DeviceBack(id) => DeviceChange { added: vec![id], ..DeviceChange::default() },
            };
            let _ = sender.send(Inbox::MicChanged { engine, change });
        });
        let silent = mics.not_responding().to_vec();
        let in_use = mics.waiting();
        self.mics = Some(mics).filter(MicEngine::is_running);
        self.apply_mix(inner);
        self.warn_not_responding(&silent);
        self.warn_in_use(inner, &in_use);
        let _ = inner.inbox.send(Inbox::Wake);
    }

    fn close_mics(&mut self, inner: &Inner) {
        self.in_song = false;
        self.monitor.stop();
        self.note_answers();
        self.mics = None;
        self.asked.clear();
        if !std::mem::take(&mut self.listened).is_empty() {
            *lock(&inner.voices) = VoiceTap::default();
        }
        self.quiet.clear();
        *lock(&inner.heard) = Heard::default();
        // An engine that is closed has nothing to say.
        self.engine += 1;
    }

    /// The knobs, for the microphones that are open.
    fn apply_mix(&mut self, inner: &Inner) {
        let Some(mics) = &self.mics else { return };
        for input in mics.inputs() {
            let Some(player) = self.players.iter().find(|p| p.id == input.player_id()) else {
                continue;
            };
            input.set_input_gain(player.input_gain);
            input.set_threshold(player.threshold);
            self.monitor.set_gain(player.id, player.mix() * self.voices_gain);
            if self.in_song || !self.audition {
                self.monitor.set_muted(player.id, player.muted_in_monitor(self.in_song));
            }
        }
        lock(&inner.heard).thresholds = self.players.iter().map(|p| (p.id, p.threshold)).collect();
        if self.audition && !self.in_song {
            self.monitor.audition(self.heard_id);
        } else {
            self.monitor.open_if_audible();
        }
    }

    /// Lets the open microphones be heard where the song is.
    fn start_monitor(&mut self, inner: &Inner) {
        let Some(mics) = &self.mics else { return };
        let offset = self.outputs.routed(Channel::Game).channel_offset.max(0) as usize;
        let Some(output) = self.outputs.game_device(&*inner.backend) else {
            self.status = output_missing();
            return;
        };
        self.monitor.start(&output, offset, mics.inputs());
        self.apply_mix(inner);
        if !self.monitor.is_running() && (!self.audition || self.heard_id.is_some()) {
            self.status = text::get("audio_input.cannot_open_monitor", "Could not open the monitor output (see log)");
        }
    }

    /// Opens the microphones that are being tried out again; players who have none any more are left out.
    fn apply_tests(&mut self, inner: &Inner) {
        self.tested = self.tested.iter().copied().filter(|id| self.player(*id).is_ok_and(|p| p.mic.is_some())).collect();
        self.close_mics(inner);
        self.status.clear();
        if !self.tested.is_empty() {
            let tested: Vec<i32> = self.tested.iter().copied().collect();
            self.open_mics(inner, &tested);
            if self.mics.is_none() {
                self.status = text::get("audio_input.cannot_open_mic", "Could not open the microphone (see log)");
            }
            self.start_monitor(inner);
        }
        self.listen_again(inner);
        self.say(DeskEvent::Changed);
    }

    /// Switched on and with a microphone. One that seems away is tried all the same: not every device is offered by
    /// name, and a wireless one comes back by itself.
    fn is_open(&self, id: i32) -> bool {
        !self.off_tonight.contains(&id) && self.mics.as_ref().is_some_and(|engine| engine.is_open(id))
    }

    /// Of a microphone that is to be open now: whether it is. Of another one: whether it opened the last time, or, never
    /// asked, whether it is plugged in. So a phone can claim one also while the desk does not listen.
    fn is_usable(&self, player: &PlayerConfig) -> bool {
        let Some(mic) = player.mic.as_ref().filter(|_| !self.off_tonight.contains(&player.id)) else { return false };
        if self.asked.get(&player.id) == Some(mic) {
            return self.is_open(player.id);
        }
        match self.answered.get(&player.id) {
            Some((asked, opened)) if asked == mic => *opened,
            _ => self.present.contains(&mic.device_id),
        }
    }

    fn note_answers(&mut self) {
        for (id, mic) in &self.asked {
            let opened = self.mics.as_ref().is_some_and(|engine| engine.is_open(*id));
            self.answered.insert(*id, (mic.clone(), opened));
        }
    }

    fn usable(&self) -> Vec<i32> {
        self.players.iter().filter(|p| !self.off_tonight.contains(&p.id) && p.mic.is_some()).map(|p| p.id).collect()
    }

    /// Opens the usable microphones to listen between songs, or closes them, as the moment wants. Nothing while the
    /// microphones are a song's or a test's.
    fn listen_again(&mut self, inner: &Inner) {
        let calibrating = self.calibration.as_ref().is_some_and(|c| c.running);
        let free = !self.in_song && !self.song_runs && self.tested.is_empty() && !calibrating;
        let wanted = if self.listening && free { self.usable() } else { Vec::new() };
        let ours = self.mics.is_none() || !self.listened.is_empty();
        if !ours || (wanted == self.listened && (wanted.is_empty() || self.mics.is_some())) {
            return;
        }
        self.close_mics(inner);
        if wanted.is_empty() {
            return;
        }
        self.open_mics(inner, &wanted);
        if self.mics.is_some() {
            self.listened = wanted;
            *lock(&inner.voices) = VoiceTap { on: true, voices: Voices::new() };
        }
    }

    /// They keep their microphone: it is there, it only did not start (switched off, or held by another program).
    fn warn_not_responding(&mut self, player_ids: &[i32]) {
        let who: Vec<String> = self.players.iter().filter(|p| player_ids.contains(&p.id)).map(mic_presence::describe).collect();
        if who.is_empty() {
            return;
        }
        let who = who.join(", ");
        let detail = if self.in_song {
            Said::format(
                "mic.not_responding_game_detail",
                "{0} — the song plays without it. Is it switched on? An app that changes sound or microphones (e.g. a volume mixer) may be holding it.",
                &[who.into()],
            )
        } else {
            not_responding_detail(&who).into()
        };
        self.tell(Notice::warning(Said::get("mic.not_responding", "Mic doesn't answer"), detail).during_song());
    }

    /// Another program has it. It is opened as soon as that one lets go.
    fn warn_in_use(&mut self, inner: &Inner, device_ids: &[String]) {
        for id in device_ids {
            let access = inner.backend.input_access(id);
            let (InputAccess::InUse { .. }, Some(note)) = (&access, access.note()) else { continue };
            let detail = Said::format(
                "mic.taken_detail",
                "{0}: {1}. Close that program; the mic connects by itself.",
                &[self.who_is_on(&[id]).into(), note.into()],
            );
            self.tell(Notice::warning(Said::get("mic.taken", "Microphone taken"), detail).during_song());
        }
    }

    // ── Plugged in and out ──────────────────────────────────────────────

    /// A player keeps a microphone that is away: wireless receivers drop out for seconds. The engine and the watch both
    /// report it; it is told once.
    fn inputs_changed(&mut self, inner: &Inner, change: &DeviceChange) {
        if change.is_empty() {
            // How a microphone can be had changed, and with it how late it is.
            self.say(DeskEvent::PlayersChanged);
            self.say(DeskEvent::Changed);
            return;
        }
        // One that is away is not usable, and one that is back may be asked again
        for (mic, opened) in self.answered.values_mut() {
            *opened = *opened && !change.removed.contains(&mic.device_id);
        }
        self.answered.retain(|_, (mic, _)| !change.added.contains(&mic.device_id));
        let mut removed: Vec<&str> = change.removed.iter().map(String::as_str).filter(|id| self.present.remove(*id)).collect();
        let mut added: Vec<&str> =
            change.added.iter().map(String::as_str).filter(|id| self.present.insert((*id).into())).collect();
        if removed.is_empty() && added.is_empty() {
            return;
        }
        // A phone takes a place; the TV says in its lane when it is away, not in a message.
        let phones: Vec<String> = added.iter().filter(|id| is_phone(id)).map(|id| (*id).to_owned()).collect();
        for device in phones {
            self.seat_phone(inner, &device);
        }
        removed.retain(|id| !is_phone(id));
        added.retain(|id| !is_phone(id));
        let gone = self.who_is_on(&removed);
        if !gone.is_empty() {
            self.tell(Notice::warning(disconnected(), waiting_detail(&gone)).during_song());
        }
        let back = self.who_is_on(&added);
        if !back.is_empty() {
            self.tell(Notice::info(Said::get("mic.reconnected", "Microphone back"), back).during_song());
        }
        for id in added.into_iter().filter(|id| self.who_is_on(&[id]).is_empty()).collect::<Vec<_>>() {
            let detail = Said::format("mic.connected_detail", "{0} — assign it in Settings → Microphones, then check its level and timing.", &[id.into()]);
            self.tell(Notice::info(Said::get("mic.connected", "Microphone connected"), detail));
        }
        self.say(DeskEvent::Changed);
    }

    /// The same, and the microphones open between songs follow.
    fn inputs_changed_now(&mut self, inner: &Inner, change: &DeviceChange) {
        self.inputs_changed(inner, change);
        self.listen_again(inner);
    }

    /// "Microphone 1 (SingStar, Left), Microphone 2 (SingStar, Right)"
    fn who_is_on(&self, device_ids: &[&str]) -> String {
        let who: Vec<String> =
            mic_presence::on_devices(&self.players, device_ids).into_iter().map(mic_presence::describe).collect();
        who.join(", ")
    }

    fn warn_missing(&mut self, player_ids: &[i32]) {
        let missing = mic_presence::missing(&self.players, &self.present);
        let who: Vec<String> = missing.into_iter().filter(|p| player_ids.contains(&p.id)).map(mic_presence::describe).collect();
        let title = match who.len() {
            0 => return,
            1 => Said::get("mic.not_found", "Microphone not found"),
            n => Said::format("mic.n_not_found", "{0} microphones not found", &[n.into()]),
        };
        self.tell(Notice::warning(title, waiting_detail(&who.join(", "))).during_song());
    }

    // ── The outputs ─────────────────────────────────────────────────────

    /// Saves the outputs, and takes along what depends on them.
    fn follow_outputs(&mut self, inner: &Inner, news: News) -> Answer<()> {
        let saved = self.outputs.document().save(&inner.store).map_err(|e| e.to_string());
        for channel in &news.route {
            inner.speakers.route(*channel, &self.outputs.routed(*channel));
        }
        self.events.extend(news.notices.into_iter().map(DeskEvent::Notice));
        if let Some(name) = news.game_lost {
            self.say(DeskEvent::GameOutputLost(name));
        }
        if news.game_moved {
            self.warn_uncalibrated();
            if !self.in_song && self.mics.is_some() && self.listened.is_empty() {
                self.start_monitor(inner);
            }
        }
        if self.sync.as_ref().is_some_and(|s| s.output_key != self.outputs.game_key()) {
            // Another latency belongs to another device, so the clicks move with it.
            self.stop_sync();
            if let Err(e) = self.start_sync(inner) {
                log::warn!("Test sync: {e}");
            }
        }
        // The delays of all players are for this output.
        self.say(DeskEvent::PlayersChanged);
        self.say(DeskEvent::Changed);
        if let Err(e) = &saved {
            log::warn!("The outputs could not be saved: {e}");
        }
        saved
    }

    /// Delays are measured for one speaker: on another one, who still has to calibrate?
    fn warn_uncalibrated(&mut self) {
        if self.outputs.is_game_unknown() {
            return;
        }
        let uncalibrated = |p: &&PlayerConfig| p.mic.is_some() && !self.outputs.mic_delay(p).calibrated;
        let who: Vec<String> = self.players.iter().filter(uncalibrated).map(PlayerConfig::mic_label).collect();
        if who.is_empty() {
            return;
        }
        let title = Said::format("calibration.needed", "Mics not calibrated for {0}", &[self.outputs.game_name().into()]);
        let detail = Said::format(
            "calibration.needed_detail",
            "{0} — scoring uses an estimate until calibrated.",
            &[who.join(", ").into()],
        );
        self.tell(Notice::warning(title, detail).with_action(NoticeAction::Calibrate));
    }

    // ── Test sync ───────────────────────────────────────────────────────

    /// Why it cannot run now.
    fn sync_blocker(&self) -> Option<String> {
        self.song_runs.then(|| text::get("sync.not_while_song", "Not while a song is running"))
    }

    fn start_sync(&mut self, inner: &Inner) -> Answer<()> {
        if self.sync.is_some() {
            return Ok(());
        }
        let device =
            self.outputs.game_device(&*inner.backend).and_then(|id| inner.backend.find(&id)).ok_or_else(output_missing)?;
        let clicks = SyncClicks::new(device.default_sample_rate_hz, SYNC_PERIOD_SEC);
        let first_click = clicks.first_click();
        let channel_offset = self.outputs.routed(Channel::Game).channel_offset.max(0) as usize;
        let options = OutputOptions { channel_offset, ..Default::default() };
        let line = inner.backend.open_output(&device.id, options, clicks.into_callback()).map_err(|e| e.to_string())?;
        let told = SyncTest { first_click_core_sec: None, latency_ms: self.outputs.game_latency_ms() };
        self.sync = Some(RunningSync { _line: line, first_click, output_key: self.outputs.game_key().to_owned(), told });
        self.say(DeskEvent::SyncTest(Some(told)));
        self.say(DeskEvent::Changed);
        let _ = inner.inbox.send(Inbox::Wake);
        Ok(())
    }

    fn stop_sync(&mut self) {
        if self.sync.take().is_some() {
            self.say(DeskEvent::SyncTest(None));
            self.say(DeskEvent::Changed);
        }
    }

    /// The first click is known a moment after the start, and better after a few blocks.
    fn follow_sync(&mut self) {
        let latency_ms = self.outputs.game_latency_ms();
        let Some(sync) = &mut self.sync else { return };
        let now = SyncTest { first_click_core_sec: sync.first_click.at_us().map(|us| us / 1e6), latency_ms };
        if now != sync.told {
            sync.told = now;
            self.say(DeskEvent::SyncTest(Some(now)));
        }
    }
}

/// A closure that may only be called once, for an iterator that has one item.
fn change_once<T>(change: impl FnOnce(&mut T)) -> impl FnMut(&mut T) {
    let mut change = Some(change);
    move |item| {
        if let Some(change) = change.take() {
            change(item);
        }
    }
}

fn spawn(name: &str, body: impl FnOnce() + Send + 'static) {
    thread::Builder::new().name(name.into()).spawn(body).expect("the system has a thread left");
}

fn inputs_of(backend: &dyn AudioBackend) -> HashSet<String> {
    offered_inputs(&backend.devices()).map(|d| d.id.clone()).collect()
}

/// Microphones saved under another name of the same device: older settings have ALSA's card number in it, which changes.
fn adopt_ids(players: &mut [PlayerConfig], backend: &dyn AudioBackend) -> bool {
    let mut changed = false;
    for mic in players.iter_mut().filter_map(|p| p.mic.as_mut()) {
        changed |= adopt_id(mic, backend);
    }
    changed
}

fn adopt_id(mic: &mut MicBinding, backend: &dyn AudioBackend) -> bool {
    let Some(device) = backend.find(&mic.device_id).filter(|d| d.is_input() && d.id != mic.device_id) else {
        return false;
    };
    log::info!("Microphone {} is now {}", mic.device_id, device.id);
    mic.device_id = device.id;
    true
}

fn save_players(store: &JsonSettingsStore, players: &[PlayerConfig]) {
    if let Err(e) = (PlayersDocument { players: players.to_vec() }).save(store) {
        log::warn!("The players could not be saved: {e}");
    }
}

fn slot_of(player: &PlayerConfig) -> Option<MicSlot> {
    let mic = player.mic.clone()?;
    Some(MicSlot { player_id: player.id, mic, input_gain: player.input_gain, threshold: player.threshold })
}

/// Four digits are kept.
fn gain_of(db: f64) -> f64 {
    (input_gain_scale::to_gain(input_gain_scale::snap_db(db)) * 1e4).round() / 1e4
}

fn threshold_of(db: f64) -> f64 {
    10f64.powf(db.round().clamp(*GATE_DB.start(), *GATE_DB.end()) / 20.0)
}

/// Whole percent up to 100 %; above, the knob has half decibels.
fn mix_of(gain: f64) -> f64 {
    if gain <= 1.0 { volume_of(gain) } else { gain }
}

fn volume_of(gain: f64) -> f64 {
    (gain.clamp(0.0, 1.0) * 100.0).round() / 100.0
}

fn waiting_detail(who: &str) -> Said {
    Said::format("mic.waiting_detail", "{0} — stays assigned and connects again by itself when it is back.", &[who.into()])
}

fn disconnected() -> Said {
    Said::get("mic.disconnected", "Microphone disconnected")
}

fn output_missing() -> String {
    text::get("audio_input.output_missing", "The game output was not found — check Audio Output")
}

pub(crate) fn not_responding_detail(who: &str) -> String {
    text::format(
        "mic.not_responding_detail",
        "{0}. Is it switched on? An app that changes sound or microphones (e.g. a volume mixer) may be holding it.",
        &[who.into()],
    )
}

impl State {
    fn meters(&mut self, heard: &[PitchSample]) -> Vec<Meter> {
        let now_sec = uk_audio::clock::now_us() / 1e6;
        let (players, quiet, in_song) = (&self.players, &mut self.quiet, self.in_song);
        let mut quiet_of = |input: &uk_audio::mics::MicInput| {
            let player = players.iter().find(|p| p.id == input.player_id())?;
            let watch = quiet.entry(player.id).or_default();
            let muted = player.muted_in_monitor(in_song);
            Some(watch.update(now_sec, input.level_rms(), input.is_gated(), player.mix(), muted))
        };
        let singers = self.mics.iter().flat_map(|mics| mics.inputs());
        let meters = singers.map(|input| {
            let note = heard.iter().find(|s| s.player_id == input.player_id() && s.midi_note >= 0.0);
            Meter {
                player_id: input.player_id(),
                level: input.level_rms(),
                gated: input.is_gated(),
                midi_note: note.map(|s| s.midi_note),
                frequency_hz: note.map(|s| s.frequency_hz),
                quiet: quiet_of(input).unwrap_or_default().into(),
            }
        });
        meters.collect()
    }
}
