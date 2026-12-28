//! The song on stage from Play to the scores: everything but the loading.
//!
//! `uk-core`'s [`GameScreens`] decides what happens and what the singers see. This gives it the clock and the microphones,
//! does what it asks for, and sends its messages. Where the sound and the pitches come from is behind two traits
//! ([`SongPlayer`], [`Microphones`]), so a rehearsal goes the same way as the party.

use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use chrono::Utc;
use uk_audio::mics::MicPace;
use uk_audio::phones::is_phone;
use uk_core::game::{Difficulty, LyricsHiding, Singer};
use uk_core::history::{Performance, PerformanceTracker};
use uk_core::localization::text;
use uk_core::playback::PlaybackState;
use uk_core::players::PlayerConfig;
use uk_core::screens::{
    COUNTDOWN_SEC, ClockReading, GameMessage, GameScreens, MicReading, NextStep, RoundSinger, SKIP_STEP_SEC, ScreenPlayer,
    ScreenSettings, SongbookCode, SyncTest,
};
use uk_core::songs::Song;
use uk_core::timing::SongTimeline;

use crate::hearing::{Hearing, ToneLateness};
use crate::ports::{Microphones, SongPlayer};
use crate::{Answer, Listener, Notice, Said, lock};

/// The household's fallback for unnamed voices and singers without their own choice.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GameDefaults {
    pub difficulty: Difficulty,
    pub manual_start: bool,
    pub ask_new_mic: bool,
    pub hold_picture: bool,
    pub voices: f64,
    pub music: f64,
    pub vocals: f64,
    /// Of the songs' volume, on mpv's cubic scale: at 0.75 the music is 7.5 dB quieter than they are, at any volume.
    pub between: f64,
    /// Half was the default before: 18 dB less, which nobody heard.
    pub between_raised: bool,
}
impl Default for GameDefaults {
    fn default() -> Self {
        Self {
            difficulty: Difficulty::default(),
            manual_start: false,
            ask_new_mic: false,
            hold_picture: true,
            voices: 1.,
            music: 1.,
            vocals: 1.,
            between: 0.75,
            between_raised: false,
        }
    }
}

impl uk_store::documents::Document for GameDefaults {
    const NAME: &'static str = "game-defaults";

    fn first_start() -> Self {
        Self::default()
    }

    fn load(settings: &impl uk_core::settings::SettingsStore) -> Self {
        let mut stored = settings.load(Self::NAME, Self::first_start());
        if !std::mem::replace(&mut stored.between_raised, true) && stored.between == 0.5 {
            stored.between = Self::default().between;
        }
        stored
    }
}

/// How often the singing is judged and the game view hears of it.
pub const PASS: Duration = Duration::from_millis(16);

#[derive(Debug, Clone, PartialEq)]
pub enum StageEvent {
    /// Ask for the [`view`](Stage::view) again.
    Changed,
    /// The score screen of a song that was sung.
    Sung(Box<Sung>),
    Notice(Notice),
}

/// A song that was sung, through or not.
#[derive(Debug, Clone, PartialEq)]
pub struct Sung {
    /// Without its notes.
    pub song: Song,
    /// Not stored yet, and of no session.
    pub performance: Performance,
}

/// What the host's window needs to know. What it may do now is `uk-core`'s `PlaybackState::can_…`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StageView {
    /// Higher is newer.
    pub revision: u32,
    pub state: PlaybackState,
    pub lyrics_hiding: LyricsHiding,
    /// It sets the speed itself.
    pub speed_round: bool,
    /// 3, 2, 1 before the song, else 0.
    pub countdown: i32,
    /// 3, 2, 1 before the speed round's speed drops back, else 0: the game shows it big.
    pub speed_drop: i32,
    pub speed: f64,
    /// A long intro or break lies ahead: [`skip_to_lyrics`](Stage::skip_to_lyrics) has somewhere to go.
    pub can_skip_to_lyrics: bool,
    /// The songbook's code fills the window.
    pub code_full_screen: bool,
    /// The result is on the TV: from the end of a song until somebody closes it ([`close_result`](Stage::close_result)) or the
    /// next song is loaded or started. After it was closed the state stays `Score`.
    pub result_open: bool,
    /// The song is being rewound: Play has to wait.
    pub busy: bool,
    /// Of the song being sung, or the last one.
    pub position: Option<StagePosition>,
}

/// For elapsed and remaining. Between two views it goes on with the speed while it is `running`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StagePosition {
    pub at_core_sec: f64,
    pub clock_sec: f64,
    pub running: bool,
    pub timeline: SongTimeline,
}

/// A song that is counted down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Start {
    /// Another one for each start.
    pub id: u32,
    pub left_sec: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartCancel {
    Done,
    /// Somebody else took the same start back.
    Already,
    /// The song runs, or it is another start.
    TooLate,
}

/// Where the game view gets its messages. It must return at once and not call the stage.
pub type SendMessage = Box<dyn FnMut(&GameMessage) + Send>;

pub struct Stage {
    inner: Arc<Inner>,
}

struct Inner {
    mics: Arc<dyn Microphones>,
    now_sec: Box<dyn Fn() -> f64 + Send + Sync>,
    state: Mutex<State>,
    /// A song begins, or the stage closes.
    wake: Condvar,
}

struct State {
    screens: GameScreens,
    send: SendMessage,
    events: Listener<StageEvent>,
    player: Option<Arc<dyn SongPlayer>>,
    singers: Vec<(Singer, Option<Difficulty>)>,
    readings: Vec<MicReading>,
    heard: Option<Heard>,
    busy: bool,
    closed: bool,
    performances: PerformanceTracker,
    revision: u32,
    told: Option<StageView>,
    hidden: Hidden,
    hold_picture: bool,
    keep: bool,
    loaded_once: bool,
    /// Somebody has closed the result of the song in `Score`.
    result_closed: bool,
    /// Counts the countdowns.
    starts: u32,
    started_core_sec: f64,
    /// The last start that was taken back.
    taken_back: Option<u32>,
}

/// Blind mode (D24), as phones switched it. Scoring does not change; kept from song to song.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Hidden {
    /// Only the words: no bars to aim at.
    pub notes: bool,
    /// No points under the lanes until the result.
    pub points: bool,
}

/// For [`Stage::hearing`].
struct Heard {
    player_id: i32,
    lateness: ToneLateness,
    /// Once the song is over and its microphones are closed.
    mic: Option<MicPace>,
}

impl Stage {
    /// Without a thread: [`run`](Self::run) starts it, or [`pass`](Self::pass) does what it does.
    /// `now_sec`: the clock of the messages ([`core_now_sec`](crate::core_now_sec), or a rehearsal's). `events`: as `send`.
    pub fn new(
        mics: Arc<dyn Microphones>,
        settings: ScreenSettings,
        now_sec: impl Fn() -> f64 + Send + Sync + 'static,
        send: SendMessage,
        events: impl Fn(StageEvent) + Send + 'static,
    ) -> Self {
        let state = State {
            screens: GameScreens::new(settings),
            hidden: Hidden::default(),
            hold_picture: true,
            keep: false,
            loaded_once: false,
            result_closed: false,
            starts: 0,
            started_core_sec: 0.0,
            taken_back: None,
            send,
            events: Box::new(events),
            player: None,
            singers: vec![],
            readings: vec![],
            heard: None,
            busy: false,
            closed: false,
            performances: PerformanceTracker::default(),
            revision: 0,
            told: None,
        };
        Self { inner: Arc::new(Inner { mics, now_sec: Box::new(now_sec), state: Mutex::new(state), wake: Condvar::new() }) }
    }

    /// Counts down and judges by itself from now on, until this is dropped.
    pub fn run(&self) {
        let inner = self.inner.clone();
        let body = move || {
            let mut due = Instant::now();
            loop {
                let mut state = lock(&inner.state);
                while !state.closed && !state.is_moving() {
                    state = inner.wake.wait(state).unwrap_or_else(std::sync::PoisonError::into_inner);
                    due = Instant::now();
                }
                if state.closed {
                    return;
                }
                inner.pass(&mut state);
                inner.finish(state);
                // Late: the next pass at once, but none that were missed.
                due = (due + PASS).max(Instant::now());
                thread::sleep(due.saturating_duration_since(Instant::now()));
            }
        };
        thread::Builder::new().name("stage".into()).spawn(body).expect("the system has a thread left");
    }

    /// One look at the clock and the microphones.
    pub fn pass(&self) {
        self.inner.change(|inner, state| inner.pass(state));
    }

    pub fn view(&self) -> StageView {
        let mut state = lock(&self.inner.state);
        state.revision += 1;
        let reading = self.inner.reading(&state);
        let position = state.screens.timeline().map(|timeline| StagePosition {
            at_core_sec: reading.at_core_sec,
            clock_sec: reading.clock_sec,
            running: reading.running,
            timeline,
        });
        StageView { position, ..state.view(reading) }
    }

    /// The microphones somebody sang into, in the song that runs or the last one.
    pub fn sung_into(&self) -> Vec<i32> {
        let state = lock(&self.inner.state);
        let Some(session) = state.screens.session() else { return Vec::new() };
        session.player_ids().filter(|id| session.scorer(*id).is_some_and(|scorer| scorer.has_sung())).collect()
    }

    /// How late the first singer's microphone hears the song and how steady the microphones are, so far or of the last song.
    /// `None` before the first one, and if nobody sings. For checks with a generated voice.
    pub fn hearing(&self) -> Option<Hearing> {
        let state = lock(&self.inner.state);
        let heard = state.heard.as_ref()?;
        Some(heard.lateness.result(heard.mic.unwrap_or_else(|| self.inner.mics.pace())))
    }

    // ── The game view ───────────────────────────────────────────────────

    pub fn set_tonight(&self, standings: Vec<uk_core::screens::Standing>) {
        self.inner.change(|_, state| state.screens.set_tonight(standings));
    }

    pub fn set_next(&self, next: Option<uk_core::screens::NextSong>) {
        self.inner.change(|_, state| state.screens.set_next(next));
    }

    /// The page's game view is ready, or loaded again: it is told everything once. Everyone with a microphone is in it.
    pub fn show(&self) {
        self.inner.change(|inner, state| {
            state.screens.set_players(on_screen(&*inner.mics));
            state.screens.tell_everything();
        });
    }

    /// Who sings the song on stage, and which voice (`uk-core`'s `duet_voices::singers`). Those without a microphone are
    /// left out. A song that runs goes on with those who started it.
    pub fn set_singers(&self, singers: Vec<Singer>) {
        self.assign(singers.into_iter().map(|singer| (singer, None)).collect());
    }

    /// The evening's lineup carries each singer's own level, independent of the microphone.
    pub fn set_lineup(&self, singers: Vec<(Singer, Difficulty)>) {
        self.assign(singers.into_iter().map(|(singer, level)| (singer, Some(level))).collect());
    }

    fn assign(&self, singers: Vec<(Singer, Option<Difficulty>)>) {
        self.inner.change(|inner, state| {
            state.singers = singers;
            state.refresh_players(&*inner.mics);
        });
    }

    /// Names, microphones or delays changed.
    pub fn players_changed(&self) {
        self.inner.change(|inner, state| state.refresh_players(&*inner.mics));
    }

    pub fn set_settings(&self, settings: ScreenSettings) {
        self.inner.change(|_, state| state.screens.set_settings(settings));
    }

    /// `None`: it is off.
    pub fn set_songbook(&self, songbook: Option<SongbookCode>) {
        self.inner.change(|_, state| state.screens.set_songbook(songbook));
    }

    /// The songbook's code fills the window. It goes by itself before the singing starts.
    pub fn set_code_full_screen(&self, full_screen: bool) {
        self.inner.change(|_, state| state.screens.set_code_full_screen(full_screen));
    }

    pub fn set_sync_test(&self, test: Option<SyncTest>) {
        self.inner.change(|_, state| state.screens.set_sync_test(test));
    }

    /// Whether a frame of the video is on the screen.
    pub fn set_has_video(&self, has_video: bool) {
        self.inner.change(|_, state| state.screens.set_has_video(has_video));
    }

    // ── The song ────────────────────────────────────────────────────────

    /// The song's sound and pictures are ready.
    pub fn load(&self, song: Song, player: Arc<dyn SongPlayer>) -> Answer<()> {
        self.inner.change(|inner, state| {
            let speed = state.screens.speed();
            match state.screens.load(song, player.length_sec()) {
                Err(no_notes) => return Err(no_notes.to_string()),
                Ok(false) => {
                    return Err(text::get("sync.not_while_song", "Not while a song is running"));
                }
                Ok(true) => {}
            }
            if state.keep || !state.loaded_once {
                state.screens.set_speed(speed);
            } else {
                state.screens.set_speed_round(false);
                state.screens.set_lyrics_hiding(LyricsHiding::None);
                state.screens.set_hide_notes(false);
                state.screens.set_hide_points(false);
                state.hidden = Hidden::default();
            }
            state.loaded_once = true;
            player.set_speed(state.screens.speed());
            state.player = Some(player);
            state.busy = false;
            state.refresh_players(&*inner.mics);
            Ok(())
        })
    }

    /// Another song starts to load, or none: the game shows its start view. Nothing happens while a song runs.
    pub fn unload(&self) {
        self.inner.change(|_, state| {
            if state.screens.unload() {
                state.player = None;
                state.busy = false;
            }
        });
    }

    /// The result has been seen: the TV goes back to what is between the songs (docs/ui, rule 14). Nothing else closes it but
    /// the next song, loaded or started by hand. False: none is open.
    pub fn close_result(&self) -> bool {
        self.inner.change(|_, state| {
            let open = state.shows_result();
            state.result_closed |= open;
            open
        })
    }

    pub fn home(&self) {
        self.rewind_then(|state, _| state.screens.home());
    }

    /// Three, two, one. After a song: the same once more.
    pub fn play(&self) {
        self.rewind_then(|state, now_sec| {
            let starts = state.screens.play(now_sec);
            if starts {
                state.starts += 1;
                state.started_core_sec = now_sec;
            }
            starts
        });
    }

    /// The countdown that runs.
    pub fn start(&self) -> Option<Start> {
        let state = lock(&self.inner.state);
        let left_sec = COUNTDOWN_SEC - ((self.inner.now_sec)() - state.started_core_sec);
        let counts = state.screens.state() == PlaybackState::Countdown;
        counts.then(|| Start { id: state.starts, left_sec: left_sec.clamp(0.0, COUNTDOWN_SEC) })
    }

    /// Back to the loaded song, as long as the start with this [`Start::id`] still counts down: never another start, and
    /// never a song that runs. Whoever comes second is told so.
    pub fn cancel_start(&self, id: u32) -> StartCancel {
        self.inner.change(|_, state| {
            if state.taken_back == Some(id) {
                StartCancel::Already
            } else if state.starts == id && state.screens.cancel_countdown() {
                state.taken_back = Some(id);
                StartCancel::Done
            } else {
                StartCancel::TooLate
            }
        })
    }

    /// After a song it is rewound first. That can take as long as loading it, so it is not done under the lock. If another
    /// song took its place meanwhile, nothing more happens.
    fn rewind_then(&self, go: impl FnOnce(&mut State, f64) -> bool) {
        let mut go = Some(go);
        let player = self.inner.change(|inner, state| {
            if state.busy {
                return None;
            }
            if state.screens.state() == PlaybackState::Score
                && let Some(player) = state.player.clone()
            {
                state.busy = true;
                return Some(player);
            }
            if let Some(go) = go.take() {
                go(state, (inner.now_sec)());
            }
            None
        });
        let Some(player) = player else { return };
        let rewound = player.rewind();
        self.inner.change(|inner, state| {
            if !state.player.as_ref().is_some_and(|now| Arc::ptr_eq(now, &player)) {
                return;
            }
            state.busy = false;
            match (rewound, go.take()) {
                (Ok(()), Some(go)) => drop(go(state, (inner.now_sec)())),
                (Err(why), _) if !why.is_empty() => {
                    state.tell(Notice::warning(Said::get("playback.cannot_replay", "Song cannot be played again"), why));
                }
                _ => {}
            }
        });
    }

    pub fn pause(&self) {
        self.inner.change(|inner, state| {
            if state.screens.state() == PlaybackState::Playing
                && let Some(player) = &state.player
            {
                player.pause();
                let reading = inner.reading(state);
                state.screens.pause(reading);
            }
        });
    }

    pub fn resume(&self) {
        self.inner.change(|inner, state| {
            if state.screens.state() == PlaybackState::Paused
                && let Some(player) = &state.player
            {
                player.play();
                let reading = inner.reading(state);
                state.screens.resume(reading);
            }
        });
    }

    /// The host's Stop: the scores. During the countdown nothing was sung yet, so there are none.
    pub fn stop(&self) {
        self.inner.change(|inner, state| {
            if !state.screens.cancel_countdown() {
                inner.stop(state);
            }
        });
    }

    /// The song's file is at its end, or it broke off. One that comes late, in the countdown of the next time, is no stop.
    pub fn ended(&self) {
        self.inner.change(|inner, state| {
            if state.is_singing() {
                inner.end(state, true);
            }
        });
    }

    /// Ahead to this game time, playing or paused: never back, at most to the end. What is jumped over counts for nobody.
    /// False: not now, or less than a second ahead.
    pub fn skip_to(&self, sec: f64) -> bool {
        self.skip(|_, _| Some(sec))
    }

    /// "+10 s".
    pub fn skip_forward(&self) -> bool {
        self.skip(|_, reading| Some(reading.clock_sec + SKIP_STEP_SEC))
    }

    /// To just before the next lyrics. False when there is no long intro or break.
    pub fn skip_to_lyrics(&self) -> bool {
        self.skip(GameScreens::lyrics_skip_target)
    }

    fn skip(&self, to_sec: impl FnOnce(&GameScreens, ClockReading) -> Option<f64>) -> bool {
        self.inner.change(|inner, state| {
            let reading = inner.reading(state);
            let target_sec = to_sec(&state.screens, reading).and_then(|sec| state.screens.skip(reading, sec));
            let (Some(target_sec), Some(player)) = (target_sec, &state.player) else {
                return false;
            };
            player.seek(target_sec);
            if let Some(heard) = &mut state.heard {
                heard.lateness.skipped();
            }
            state.say(StageEvent::Changed);
            true
        })
    }

    /// Only the words are drawn, the notes not.
    pub fn set_hide_notes(&self, hide: bool) {
        self.inner.change(|_, state| {
            state.hidden.notes = hide;
            state.screens.set_hide_notes(hide);
        });
    }

    /// The points are shown only at the end.
    pub fn set_hide_points(&self, hide: bool) {
        self.inner.change(|_, state| {
            state.hidden.points = hide;
            state.screens.set_hide_points(hide);
        });
    }

    pub fn hidden(&self) -> Hidden {
        lock(&self.inner.state).hidden
    }

    /// Delay the TV lyrics and lanes by the speaker latency, without moving the audio clock.
    pub fn hold_picture(&self, on: bool) {
        lock(&self.inner.state).hold_picture = on;
    }

    pub fn keep(&self) -> bool {
        lock(&self.inner.state).keep
    }

    /// The next successful load uses these switches. Restarting the current song leaves them alone.
    pub fn set_keep(&self, keep: bool) {
        lock(&self.inner.state).keep = keep;
    }

    pub fn set_lyrics_hiding(&self, hiding: LyricsHiding) {
        self.inner.change(|_, state| state.screens.set_lyrics_hiding(hiding));
    }

    /// The same, with any hiding. While it is on, [`set_speed`](Self::set_speed) does nothing.
    pub fn set_speed_round(&self, on: bool) {
        self.inner.change(|_, state| {
            let speed = state.screens.set_speed_round(on);
            state.follow_speed(speed);
        });
    }

    /// 0.5 to 2, for this song.
    pub fn set_speed(&self, speed: f64) {
        self.inner.change(|_, state| {
            let speed = state.screens.set_speed(speed);
            state.follow_speed(speed);
        });
    }

    // ── What the desk reports ───────────────────────────────────────────

    /// The game's speaker was unplugged. On another one the song would be out of step with the lyrics.
    pub fn output_lost(&self, name: &str) {
        let stopped = self.inner.change(|inner, state| {
            let stopped = inner.stop(state);
            if stopped {
                let detail = Said::format(
                    "playback.output_lost_detail",
                    "{0}. Plug it back in and press Play, or choose another output under Audio Output.",
                    &[name.into()],
                );
                let title = Said::get("playback.output_lost", "Game output disconnected — song stopped");
                state.tell(Notice::warning(title, detail).during_song());
            }
            stopped
        });
        if stopped {
            self.home();
        }
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        let mut state = lock(&self.inner.state);
        self.inner.stop(&mut state);
        state.closed = true;
        self.inner.wake.notify_all();
    }
}

impl Inner {
    fn change<T>(&self, change: impl FnOnce(&Self, &mut State) -> T) -> T {
        let mut state = lock(&self.state);
        let answer = change(self, &mut state);
        self.finish(state);
        answer
    }

    /// Sends what is to be sent.
    fn finish(&self, mut state: MutexGuard<'_, State>) {
        state.result_closed &= state.screens.state() == PlaybackState::Score;
        state.send_messages();
        if let Some(sung) = self.sung(&mut state) {
            state.say(StageEvent::Sung(Box::new(sung)));
        }
        let view = StageView { revision: 0, ..state.view(self.reading(&state)) };
        if state.told.replace(view) != Some(view) {
            state.say(StageEvent::Changed);
        }
        if state.is_moving() {
            self.wake.notify_all();
        }
    }

    fn sung(&self, state: &mut State) -> Option<Sung> {
        let started_at_utc = state.performances.next(state.screens.state(), Utc::now())?;
        // The names are the round's, from when the song began (core, 64842e6)
        let performance = state.screens.performance(started_at_utc, None)?;
        let song = Song { notes: None, ..state.screens.session()?.song().clone() };
        Some(Sung { song, performance })
    }

    fn pass(&self, state: &mut State) {
        if !state.is_moving() {
            return;
        }
        let mut readings = std::mem::take(&mut state.readings);
        self.mics.read(&mut readings);
        let reading = self.reading(state);
        state.listen(reading, &readings);
        state.screens.set_silent(self.mics.silent());
        let next = state.screens.advance(reading, &readings);
        state.readings = readings;
        match next {
            None => {}
            Some(NextStep::StartSong) => self.start_song(state),
            Some(NextStep::SetSpeed(speed)) => state.follow_speed(Some(speed)),
            Some(NextStep::StopSong) => drop(self.stop(state)),
        }
    }

    fn start_song(&self, state: &mut State) {
        // The last number is on the screens before the microphones open, which can take a moment.
        state.send_messages();
        state.refresh_players(&*self.mics);
        let Some(player) = state.player.clone() else {
            return;
        };
        let mut ids: Vec<i32> = self.singers(state).iter().map(|s| s.player.player_id).collect();
        ids.sort_unstable();
        self.mics.start(&ids);
        player.set_speed(state.screens.speed());
        player.play();
        let reading = self.reading(state);
        let starts = state.screens.start(reading, player.length_sec());
        state.heard = if starts { state.await_tones() } else { None };
        if !starts {
            player.pause();
            self.mics.stop();
        }
    }

    /// The scores first, then the silence. False if no song ran.
    fn stop(&self, state: &mut State) -> bool {
        self.end(state, false)
    }

    fn end(&self, state: &mut State, by_itself: bool) -> bool {
        let reading = self.reading(state);
        let stopped = if by_itself { state.screens.media_ended(reading) } else { state.screens.stop(reading) };
        if stopped {
            state.send_messages();
            if let Some(player) = &state.player {
                player.pause();
            }
            if let Some(heard) = &mut state.heard {
                heard.mic = Some(self.mics.pace());
            }
            self.mics.stop();
        }
        stopped
    }

    fn reading(&self, state: &State) -> ClockReading {
        let player = state.player.as_ref();
        ClockReading {
            at_core_sec: (self.now_sec)(),
            clock_sec: player.map_or(0.0, |p| p.position_sec()),
            running: player.is_some_and(|p| p.is_running()),
            output_latency_ms: if state.hold_picture { self.mics.output_latency_ms() } else { 0. },
        }
    }

    fn singers(&self, state: &State) -> Vec<RoundSinger> {
        state.round_singers(&*self.mics)
    }
}

impl State {
    fn say(&mut self, event: StageEvent) {
        (self.events)(event);
    }

    fn tell(&mut self, notice: Notice) {
        self.say(StageEvent::Notice(notice));
    }

    fn view(&self, reading: ClockReading) -> StageView {
        StageView {
            revision: self.revision,
            state: self.screens.state(),
            lyrics_hiding: self.screens.lyrics_hiding(),
            speed_round: self.screens.is_speed_round(),
            countdown: self.screens.countdown(),
            speed_drop: self.screens.speed_drop(),
            speed: self.screens.speed(),
            can_skip_to_lyrics: self.screens.lyrics_skip_target(reading).is_some(),
            code_full_screen: self.screens.code_full_screen(),
            result_open: self.shows_result(),
            busy: self.busy,
            position: None,
        }
    }

    /// Something happens by itself.
    fn is_moving(&self) -> bool {
        matches!(self.screens.state(), PlaybackState::Countdown | PlaybackState::Playing)
    }

    fn shows_result(&self) -> bool {
        self.screens.state() == PlaybackState::Score && !self.result_closed
    }

    fn is_singing(&self) -> bool {
        matches!(self.screens.state(), PlaybackState::Playing | PlaybackState::Paused)
    }

    fn send_messages(&mut self) {
        for message in self.screens.take_messages() {
            (self.send)(&message);
        }
    }

    fn follow_speed(&self, speed: Option<f64>) {
        if let (Some(speed), Some(player)) = (speed, &self.player) {
            player.set_speed(speed);
        }
    }

    fn await_tones(&self) -> Option<Heard> {
        let session = self.screens.session()?;
        let player_id = session.player_ids().next()?;
        let (track, song) = (session.track_of(player_id)?, session.song());
        Some(Heard { player_id, lateness: ToneLateness::new(track, song.bpm, song.gap_ms), mic: None })
    }

    /// With what the scorer gets.
    fn listen(&mut self, reading: ClockReading, readings: &[MicReading]) {
        if let Some(heard) = self.heard.as_mut().filter(|_| self.screens.state() == PlaybackState::Playing) {
            let midi_note = readings.iter().find(|r| r.player_id == heard.player_id).map_or(-1.0, |r| r.midi_note);
            heard.lateness.pass(reading.clock_sec, self.screens.speed(), midi_note);
        }
    }

    fn round_singers(&self, mics: &dyn Microphones) -> Vec<RoundSinger> {
        let players = mics.players();
        let with_mic = |(singer, level): &(Singer, Option<Difficulty>)| {
            let player = players.iter().find(|p| p.id == singer.player_id && p.mic.is_some())?;
            Some(RoundSinger {
                player: on_stage(player),
                voice: singer.voice,
                mic_delay_ms: mics.mic_delay_ms(player.id),
                difficulty: level.unwrap_or_else(|| player.difficulty()),
            })
        };
        self.singers.iter().filter_map(with_mic).collect()
    }

    fn refresh_players(&mut self, mics: &dyn Microphones) {
        self.screens.set_players(on_screen(mics));
        let singers = self.round_singers(mics);
        self.screens.set_singers(singers);
    }
}

fn on_screen(mics: &dyn Microphones) -> Vec<ScreenPlayer> {
    mics.players().iter().filter(|p| p.mic.is_some()).map(on_stage).collect()
}

fn on_stage(player: &PlayerConfig) -> ScreenPlayer {
    let phone = player.mic.as_ref().is_some_and(|mic| is_phone(&mic.device_id));
    ScreenPlayer { phone, ..ScreenPlayer::new(player) }
}
