//! The song on stage from Play to the scores: the part of Ultrastar DJ's `PlaybackService` that is not about loading.
//!
//! `uk-core`'s [`GameScreens`] decides what happens and what the singers see. This gives it the clock and the microphones,
//! does what it asks for, and sends its messages. Where the sound and the pitches come from is behind two traits
//! ([`SongPlayer`], [`Microphones`]), so a rehearsal goes the same way as the party.

use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use chrono::Utc;
use uk_core::displays::DisplayId;
use uk_core::game::{Difficulty, LyricsHiding, Singer};
use uk_core::history::{Performance, PerformanceTracker, ScoreTrend};
use uk_core::localization::text;
use uk_core::playback::PlaybackState;
use uk_core::players::PlayerConfig;
use uk_core::screens::{
    ClockReading, GameMessage, GameScreens, MicReading, NextStep, RoundSinger, SKIP_STEP_SEC, ScreenPlayer, ScreenSettings,
    SongbookCode, SyncTest,
};
use uk_core::songs::Song;
use uk_core::timing::SongTimeline;

use crate::ports::{Microphones, SongPlayer};
use crate::{Answer, Listener, Notice, lock};

/// How often the singing is judged and the displays hear of it.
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

/// What the DJ's window needs to know. What it may do now is `uk-core`'s `PlaybackState::can_…`.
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
    /// 3, 2, 1 before the speed round's speed drops back, else 0: the displays show it big.
    pub speed_drop: i32,
    pub speed: f64,
    /// A long intro or break lies ahead: [`skip_to_lyrics`](Stage::skip_to_lyrics) has somewhere to go.
    pub can_skip_to_lyrics: bool,
    /// The songbook's code fills the displays, or the DJ's window when there is none.
    pub code_full_screen: bool,
    pub any_display_open: bool,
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

/// Where the singers' screens get their messages. It must return at once and not call the stage.
pub type SendMessage = Box<dyn FnMut(DisplayId, &GameMessage) + Send>;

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
    /// Who is on which display, open or not.
    assigned: Vec<(DisplayId, Vec<i32>)>,
    open: Vec<DisplayId>,
    singers: Vec<Singer>,
    difficulty: Difficulty,
    readings: Vec<MicReading>,
    busy: bool,
    closed: bool,
    performances: PerformanceTracker,
    revision: u32,
    told: Option<StageView>,
}

impl Stage {
    /// Without a thread: [`run`](Self::run) starts it, or [`pass`](Self::pass) does what it does.
    /// `now_sec`: the clock of the messages ([`core_now_sec`](crate::core_now_sec), or a rehearsal's). `events`: as `send`.
    pub fn new(
        mics: Arc<dyn Microphones>,
        settings: ScreenSettings,
        difficulty: Difficulty,
        now_sec: impl Fn() -> f64 + Send + Sync + 'static,
        send: SendMessage,
        events: impl Fn(StageEvent) + Send + 'static,
    ) -> Self {
        let state = State {
            screens: GameScreens::new(settings),
            send,
            events: Box::new(events),
            player: None,
            assigned: vec![],
            open: vec![],
            singers: vec![],
            difficulty,
            readings: vec![],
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

    // ── Displays ────────────────────────────────────────────────────────

    /// The view in a display's window is ready, or loaded again: it is told everything once.
    pub fn open_display(&self, id: DisplayId) {
        self.inner.change(|inner, state| {
            let players = state.players_on(id, &inner.mics.players());
            state.screens.open_display(id, players);
            if !state.open.contains(&id) {
                state.open.push(id);
            }
        });
    }

    /// Its singers no longer see the notes, so a song that runs stops.
    pub fn close_display(&self, id: DisplayId) {
        self.inner.change(|inner, state| {
            if !state.open.contains(&id) {
                return;
            }
            let stopped = inner.stop(state);
            state.open.retain(|open| *open != id);
            state.screens.close_display(id);
            if stopped {
                let title = text::format("playback.display_closed", "Display {0} closed — song stopped", &[id.number().into()]);
                let detail = text::get(
                    "playback.display_closed_detail",
                    "Open it again under Game Displays and press Play to sing the song again.",
                );
                state.tell(Notice::warning(title, detail));
            }
        });
    }

    /// The screen a display was on is gone. With singers on it the song stops and goes back to its start. `name`: the
    /// screen's.
    pub fn screen_lost(&self, id: DisplayId, name: &str) {
        let title = text::format("playback.screen_lost", "Display {0}: {1} disconnected", &[id.number().into(), name.into()]);
        let stopped = self.inner.change(|inner, state| {
            let has_singers = state.assigned.iter().any(|(display, ids)| *display == id && !ids.is_empty());
            let stopped = has_singers && inner.stop(state);
            state.tell(if stopped {
                let detail = text::get(
                    "playback.screen_lost_stopped_detail",
                    "Plug the screen back in and press Play, or move the singers to the other display.",
                );
                Notice::warning(text::format("playback.screen_lost_stopped", "{0} — song stopped", &[title.into()]), detail)
            } else {
                let detail = text::get(
                    "playback.screen_lost_detail",
                    "The display waits next to the DJ window and goes back when the screen is plugged in again.",
                );
                Notice::warning(title, detail)
            });
            stopped
        });
        if stopped {
            self.home();
        }
    }

    /// Who is on which display, open or not.
    pub fn set_assignments(&self, assigned: Vec<(DisplayId, Vec<i32>)>) {
        self.inner.change(|inner, state| {
            state.assigned = assigned;
            state.refresh_players(&*inner.mics);
        });
    }

    /// Who sings the song on stage, and which voice (`uk-core`'s `duet_voices::singers`). Those without a microphone are
    /// left out. A song that runs goes on with those who started it.
    pub fn set_singers(&self, singers: Vec<Singer>) {
        self.inner.change(|inner, state| {
            state.singers = singers;
            state.refresh_players(&*inner.mics);
        });
    }

    /// Names, microphones or delays changed.
    pub fn players_changed(&self) {
        self.inner.change(|inner, state| state.refresh_players(&*inner.mics));
    }

    /// Display 1 opens with the song and closes after it.
    pub fn set_single_screen(&self, single_screen: bool) {
        self.inner.change(|_, state| state.screens.set_single_screen(single_screen));
    }

    pub fn set_settings(&self, settings: ScreenSettings) {
        self.inner.change(|_, state| state.screens.set_settings(settings));
    }

    /// `None`: it is off.
    pub fn set_songbook(&self, songbook: Option<SongbookCode>) {
        self.inner.change(|_, state| state.screens.set_songbook(songbook));
    }

    /// The songbook's code fills the displays. It goes by itself before the singing starts.
    pub fn set_code_full_screen(&self, full_screen: bool) {
        self.inner.change(|_, state| state.screens.set_code_full_screen(full_screen));
    }

    /// The singers' graphs for the score screen that is open, by player. Too late they are nowhere.
    pub fn set_trends(&self, trends: &[(i32, ScoreTrend)]) {
        self.inner.change(|_, state| state.screens.set_trends(trends));
    }

    pub fn set_sync_test(&self, test: Option<SyncTest>) {
        self.inner.change(|_, state| state.screens.set_sync_test(test));
    }

    /// Whether a frame of the video is on the screens.
    pub fn set_has_video(&self, has_video: bool) {
        self.inner.change(|_, state| state.screens.set_has_video(has_video));
    }

    // ── The song ────────────────────────────────────────────────────────

    /// The song's sound and pictures are ready.
    pub fn load(&self, song: Song, player: Arc<dyn SongPlayer>) -> Answer<()> {
        self.inner.change(|inner, state| {
            match state.screens.load(song, player.length_sec()) {
                Err(no_notes) => return Err(no_notes.to_string()),
                Ok(false) => {
                    return Err(text::get("sync.not_while_song", "Not while a song is running"));
                }
                Ok(true) => {}
            }
            player.set_speed(state.screens.speed());
            state.player = Some(player);
            state.busy = false;
            state.refresh_players(&*inner.mics);
            Ok(())
        })
    }

    /// Another song starts to load, or none: the displays show their start view. Nothing happens while a song runs.
    pub fn unload(&self) {
        self.inner.change(|_, state| {
            if state.screens.unload() {
                state.player = None;
                state.busy = false;
            }
        });
    }

    /// How strict the next song is judged for players who have no difficulty of their own.
    pub fn set_difficulty(&self, difficulty: Difficulty) {
        self.inner.change(|_, state| state.difficulty = difficulty);
    }

    pub fn home(&self) {
        self.rewind_then(|state, _| state.screens.home());
    }

    pub fn get_ready(&self) {
        self.rewind_then(|state, _| state.screens.get_ready());
    }

    /// Three, two, one. After a song: the same once more.
    pub fn play(&self) {
        self.rewind_then(|state, now_sec| state.screens.play(now_sec));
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
                    state.tell(Notice::warning(text::get("playback.cannot_replay", "Song cannot be played again"), why));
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

    /// The DJ's Stop: the scores. During the countdown nothing was sung yet, so there are none.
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
            state.say(StageEvent::Changed);
            true
        })
    }

    /// A party rule: kept from song to song.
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
                let detail = text::format(
                    "playback.output_lost_detail",
                    "{0}. Plug it back in and press Play, or choose another output under Audio Output.",
                    &[name.into()],
                );
                let title = text::get("playback.output_lost", "Game output disconnected — song stopped");
                state.tell(Notice::warning(title, detail));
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
        let players = self.mics.players();
        let name_of = |id| players.iter().find(|p| p.id == id)?.singer_name.clone();
        let performance = state.screens.performance(started_at_utc, None, name_of)?;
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
        if !state.screens.start(reading, player.length_sec()) {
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
            output_latency_ms: self.mics.output_latency_ms(),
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
            any_display_open: self.screens.any_display_open(),
            code_full_screen: self.screens.code_full_screen(),
            busy: self.busy,
            position: None,
        }
    }

    /// Something happens by itself.
    fn is_moving(&self) -> bool {
        matches!(self.screens.state(), PlaybackState::Countdown | PlaybackState::Playing)
    }

    fn is_singing(&self) -> bool {
        matches!(self.screens.state(), PlaybackState::Playing | PlaybackState::Paused)
    }

    fn send_messages(&mut self) {
        for (display, message) in self.screens.take_messages() {
            (self.send)(display, &message);
        }
    }

    fn follow_speed(&self, speed: Option<f64>) {
        if let (Some(speed), Some(player)) = (speed, &self.player) {
            player.set_speed(speed);
        }
    }

    fn players_on(&self, id: DisplayId, players: &[PlayerConfig]) -> Vec<ScreenPlayer> {
        let ids = self.assigned.iter().find(|(display, _)| *display == id).map_or(&[][..], |(_, ids)| ids);
        ScreenPlayer::on_display(players, ids)
    }

    fn round_singers(&self, mics: &dyn Microphones) -> Vec<RoundSinger> {
        let players = mics.players();
        let with_mic = |singer: &Singer| {
            let player = players.iter().find(|p| p.id == singer.player_id && p.mic.is_some())?;
            Some(RoundSinger {
                player: ScreenPlayer::new(player),
                voice: singer.voice,
                mic_delay_ms: mics.mic_delay_ms(player.id),
                difficulty: player.difficulty_or(self.difficulty),
            })
        };
        self.singers.iter().filter_map(with_mic).collect()
    }

    fn refresh_players(&mut self, mics: &dyn Microphones) {
        let players = mics.players();
        for id in self.open.clone() {
            let on_display = self.players_on(id, &players);
            self.screens.set_players(id, on_display);
        }
        let singers = self.round_singers(mics);
        self.screens.set_singers(singers);
    }
}
