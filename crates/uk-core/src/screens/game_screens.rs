use super::round::Round;
use super::{
    DisplayMessage, GameMessage, Lane, MicReading, ModeMessage, PhraseMessage, RoundSinger, ScoreMessage, ScreenPlayer,
    ScreenSettings, SongMessage, SongbookCode, StageMessage, SyncTestMessage, TickMessage,
};
use crate::displays::DisplayId;
use crate::game::{Difficulty, GameSession, NoNotes, PlaybackMode, duet_voices};
use crate::playback::{PlaybackEvent, PlaybackState};
use crate::songs::Song;
use crate::timing::SongTimeline;
use crate::timing::latency_model;

const COUNTDOWN_FROM: i32 = 3;

/// At most 60 ticks a second for the view. A little less than a sixtieth, so that a pass every 16 ms always sends one.
const MIN_TICK_SEC: f64 = 0.015;

const SPEED_ROUND_UPDATE_SEC: f64 = 0.1;
const SPEED_ROUND_MAX: f64 = 2.0;
const SPEED_ROUND_CYCLES: f64 = 3.0;

/// The player's clock, read once: everything in a pass uses the same times.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ClockReading {
    /// The app's steady clock at the reading.
    pub at_core_sec: f64,
    /// [`GameClock::position_sec`](crate::playback::GameClock::position_sec).
    pub clock_sec: f64,
    /// [`GameClock::is_running`](crate::playback::GameClock::is_running): false also while a stream is filling up.
    pub running: bool,
    /// Of the game output.
    pub output_latency_ms: f64,
}

/// What the app has to do now. Each comes once.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NextStep {
    /// The 3-2-1 is over: start the microphones and the media, then call [`GameScreens::start`].
    StartSong,
    /// The speed round: play at this speed from now on.
    SetSpeed(f64),
    /// The song is over: call [`GameScreens::stop`], then stop the media and the microphones.
    StopSong,
}

/// Audio Output → Test sync.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SyncTest {
    /// `None`: no click yet.
    pub first_click_core_sec: Option<f64>,
    pub latency_ms: f64,
}

/// The game channel as the singers see it: the playback state, the 3-2-1, the round being sung, and the messages for
/// every open display. No clock and no thread of its own: while a countdown or a song runs, the app calls
/// [`advance`](Self::advance) about 60 times a second, and after every call sends what
/// [`take_messages`](Self::take_messages) gives.
///
/// A method that answers `false` was not allowed in the current state ([`PlaybackState::after`]) and changed nothing.
#[derive(Debug, Default)]
pub struct GameScreens {
    state: PlaybackState,
    screens: Vec<Screen>,
    single_screen: bool,
    settings: ScreenSettings,
    songbook: Option<SongbookCode>,
    sync_test: Option<SyncTest>,
    has_video: bool,
    mode: PlaybackMode,
    speed: Speed,
    song: Option<Loaded>,
    singers: Vec<RoundSinger>,
    countdown: Option<Countdown>,
    round: Option<Round>,
    /// The last one, for displays that open between two passes.
    reading: ClockReading,
    last_tick_core_sec: Option<f64>,
    speed_round_core_sec: Option<f64>,
    messages: Vec<(DisplayId, GameMessage)>,
}

#[derive(Debug)]
struct Screen {
    id: DisplayId,
    players: Vec<ScreenPlayer>,
    /// Indices into the singers, top to bottom. Fixed while a song runs.
    lanes: Vec<usize>,
    /// Opened on the score screen: it did not take part in that song, so it shows the start view.
    sits_out: bool,
}

#[derive(Debug)]
struct Loaded {
    song: Song,
    media_length_sec: Option<f64>,
}

#[derive(Debug, Clone, Copy)]
struct Countdown {
    since_core_sec: f64,
    left: i32,
    over: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Speed(f64);

impl Default for Speed {
    fn default() -> Self {
        Self(1.0)
    }
}

/// Who the beats of a tick are for.
#[derive(Clone, Copy, PartialEq)]
enum Beats {
    Untold,
    All,
}

impl GameScreens {
    pub fn new(settings: ScreenSettings) -> Self {
        Self { settings, ..Self::default() }
    }

    pub fn state(&self) -> PlaybackState {
        self.state
    }

    pub fn mode(&self) -> PlaybackMode {
        self.mode
    }

    pub fn speed(&self) -> f64 {
        self.speed.0
    }

    /// The round being sung, or the last one until the next begins.
    pub fn session(&self) -> Option<&GameSession> {
        self.round.as_ref().map(|r| &r.session)
    }

    /// The length of the same round and where it begins, for elapsed and remaining time.
    pub fn timeline(&self) -> Option<SongTimeline> {
        self.round.as_ref().map(|r| r.timeline)
    }

    /// In single-screen mode Display 1 opens with the song.
    pub fn any_display_open(&self) -> bool {
        self.single_screen || !self.screens.is_empty()
    }

    /// What to send, in this order.
    #[must_use]
    pub fn take_messages(&mut self) -> Vec<(DisplayId, GameMessage)> {
        std::mem::take(&mut self.messages)
    }

    // ── Displays ────────────────────────────────────────────────────────

    /// A display opened, or its view was loaded again: it gets everything once. `players`:
    /// [`ScreenPlayer::on_display`].
    pub fn open_display(&mut self, id: DisplayId, players: Vec<ScreenPlayer>) {
        self.close_display(id);
        let sits_out = self.state == PlaybackState::Score;
        let lanes = lanes_of(&players, self.singers_now());
        self.screens.push(Screen { id, players, lanes, sits_out });
        self.screens.sort_by_key(|s| s.id);

        let Some(screen) = self.screens.iter().find(|s| s.id == id) else { return };
        let mut messages = vec![GameMessage::Settings(self.settings), self.display_message(screen)];
        messages.extend(self.song_message(screen));
        messages.push(GameMessage::Mode(ModeMessage { mode: self.mode }));
        messages.push(self.stage_message(screen));
        messages.extend(self.in_song().and_then(|_| self.tick_message(screen, Beats::All)));
        messages.extend(self.sync_test.map(sync_test_message));
        self.messages.extend(messages.into_iter().map(|m| (id, m)));
    }

    /// The caller decides what a display that closes during a song means (Ultrastar DJ stops the song).
    pub fn close_display(&mut self, id: DisplayId) {
        self.screens.retain(|s| s.id != id);
        self.messages.retain(|(to, _)| *to != id);
    }

    /// The display's players, their names or microphones changed. A song that runs keeps its lanes.
    pub fn set_players(&mut self, id: DisplayId, players: Vec<ScreenPlayer>) {
        let Some(screen) = self.screens.iter_mut().find(|s| s.id == id && s.players != players) else { return };
        screen.players = players;
        self.send(|me, screen| (screen.id == id).then(|| me.display_message(screen)));
        self.singers_changed(Some(id));
    }

    pub fn set_single_screen(&mut self, single_screen: bool) {
        if std::mem::replace(&mut self.single_screen, single_screen) != single_screen {
            self.send(|me, screen| Some(me.display_message(screen)));
        }
    }

    /// `None`: the songbook is off.
    pub fn set_songbook(&mut self, songbook: Option<SongbookCode>) {
        if self.songbook != songbook {
            self.songbook = songbook;
            self.send(|me, screen| Some(me.display_message(screen)));
        }
    }

    pub fn set_settings(&mut self, settings: ScreenSettings) {
        if self.settings != settings {
            self.settings = settings;
            self.send(|me, _| Some(GameMessage::Settings(me.settings)));
        }
    }

    /// `None`: the test is over.
    pub fn set_sync_test(&mut self, test: Option<SyncTest>) {
        if self.sync_test != test {
            self.sync_test = test;
            let ended = SyncTestMessage { running: false, first_click_core_sec: None, latency_ms: 0.0 };
            self.send(|_, _| Some(test.map_or(GameMessage::SyncTest(ended), sync_test_message)));
        }
    }

    /// Whether a frame of the video is on the screen.
    pub fn set_has_video(&mut self, has_video: bool) {
        if std::mem::replace(&mut self.has_video, has_video) != has_video {
            self.send_stage();
        }
    }

    // ── The song ────────────────────────────────────────────────────────

    /// A song is loaded and its media ready. Its speed is 1 again. `media_length_sec`: as for
    /// [`SongTimeline::new`](crate::timing::SongTimeline::new).
    pub fn load(&mut self, song: Song, media_length_sec: Option<f64>) -> Result<bool, NoNotes> {
        if song.notes.as_ref().is_none_or(Vec::is_empty) {
            return Err(NoNotes);
        }

        if !self.go(PlaybackEvent::SongLoaded) {
            return Ok(false);
        }

        self.round = None;
        self.speed = Speed::default();
        self.song = Some(Loaded { song, media_length_sec });
        self.send_song();
        self.send_stage();
        Ok(true)
    }

    /// The song is gone, or another one starts to load.
    pub fn unload(&mut self) -> bool {
        self.go(PlaybackEvent::SongUnloaded) && {
            (self.song, self.round, self.has_video) = (None, None, false);
            self.send_stage();
            true
        }
    }

    /// Who sings, and which voice ([`duet_voices::singers`]). A song that runs goes on with those who started it.
    pub fn set_singers(&mut self, singers: Vec<RoundSinger>) {
        if self.singers != singers {
            self.singers = singers;
            self.singers_changed(None);
        }
    }

    /// Back to the start view.
    pub fn home(&mut self) -> bool {
        self.go(PlaybackEvent::Home) && self.send_stage()
    }

    pub fn get_ready(&mut self) -> bool {
        self.go(PlaybackEvent::GetReady) && self.send_stage()
    }

    /// Starts the 3-2-1. When it is over, [`advance`](Self::advance) asks for the song.
    pub fn play(&mut self, at_core_sec: f64) -> bool {
        self.go(PlaybackEvent::Play) && {
            self.round = None;
            self.countdown = Some(Countdown { since_core_sec: at_core_sec, left: COUNTDOWN_FROM, over: false });
            self.send_stage()
        }
    }

    /// Nothing was sung, so no scores.
    pub fn cancel_countdown(&mut self) -> bool {
        self.go(PlaybackEvent::CountdownCancelled) && self.send_stage()
    }

    /// The media plays: the round begins. `media_length_sec`: if it is known only now.
    pub fn start(&mut self, reading: ClockReading, difficulty: Difficulty, media_length_sec: Option<f64>) -> bool {
        if self.state != PlaybackState::Countdown {
            return false;
        }

        let Some(loaded) = &mut self.song else { return false };
        loaded.media_length_sec = media_length_sec.or(loaded.media_length_sec);
        let Ok(mut round) = Round::new(&loaded.song, self.singers.clone(), difficulty, loaded.media_length_sec) else {
            return false;
        };
        (round.session.speed, round.session.mode) = (self.speed.0, self.mode);
        self.go(PlaybackEvent::CountdownDone);
        self.round = Some(round);
        self.reading = reading;
        self.speed_round_core_sec = None;
        self.refresh_lanes();
        self.send_song();
        self.send_stage();
        self.send_tick(Beats::All);
        true
    }

    pub fn pause(&mut self, reading: ClockReading) -> bool {
        self.go(PlaybackEvent::Pause) && self.send_still(reading)
    }

    pub fn resume(&mut self, reading: ClockReading) -> bool {
        self.go(PlaybackEvent::Resume) && self.send_still(reading)
    }

    /// The song was moved to another place: what was sung from there on does not count any more.
    pub fn jump(&mut self, reading: ClockReading) -> bool {
        let position_sec = self.position_sec(reading);
        if !matches!(self.state, PlaybackState::Playing | PlaybackState::Paused) {
            return false;
        }

        let Some(round) = &mut self.round else { return false };
        round.jump(position_sec);
        self.reading = reading;
        self.send_song();
        self.send_tick(Beats::All);
        true
    }

    /// The DJ's Stop, or the end of the song: the scores.
    pub fn stop(&mut self, reading: ClockReading) -> bool {
        let position_sec = self.position_sec(reading);
        self.go(PlaybackEvent::Stop) && {
            let nobody =
                ScoreMessage { at_core_sec: reading.at_core_sec, rows: Vec::new(), stopped_at_sec: None, speed: self.speed.0 };
            let score = self.round.as_ref().map_or(nobody, |r| r.score(reading.at_core_sec, position_sec, reading.clock_sec));
            self.send(|_, _| Some(GameMessage::Score(score.clone())));
            self.send_stage()
        }
    }

    /// The new speed, if it changed: entering and leaving the speed round sets it to 1.
    pub fn set_mode(&mut self, mode: PlaybackMode) -> Option<f64> {
        let before = std::mem::replace(&mut self.mode, mode);
        if before == mode {
            return None;
        }

        if let Some(round) = &mut self.round {
            round.session.mode = mode;
        }

        self.speed_round_core_sec = None;
        self.send(|me, _| Some(GameMessage::Mode(ModeMessage { mode: me.mode })));
        if [before, mode].contains(&PlaybackMode::SpeedRound) { self.set_speed(1.0) } else { None }
    }

    /// 0.5 to 2; the new speed, if it changed.
    pub fn set_speed(&mut self, speed: f64) -> Option<f64> {
        let speed = speed.clamp(0.5, 2.0);
        if (speed - self.speed.0).abs() < 0.001 {
            return None;
        }

        self.speed = Speed(speed);
        // After the song the speed it was sung at is part of its result.
        if matches!(self.state, PlaybackState::Playing | PlaybackState::Paused)
            && let Some(round) = &mut self.round
        {
            round.session.speed = speed;
        }

        // While playing the next pass tells it.
        if self.state == PlaybackState::Paused {
            self.send_tick(Beats::Untold);
        }

        Some(speed)
    }

    /// One pass: counts down, or judges what is sung now. Call it about 60 times a second in
    /// [`Countdown`](PlaybackState::Countdown) and [`Playing`](PlaybackState::Playing); in other states it does nothing.
    pub fn advance(&mut self, reading: ClockReading, mics: &[MicReading]) -> Option<NextStep> {
        match self.state {
            PlaybackState::Countdown => self.count_down(reading.at_core_sec),
            PlaybackState::Playing => self.sing(reading, mics),
            _ => None,
        }
    }

    fn count_down(&mut self, at_core_sec: f64) -> Option<NextStep> {
        let countdown = self.countdown.as_mut().filter(|c| !c.over)?;
        let left = COUNTDOWN_FROM - (at_core_sec - countdown.since_core_sec).floor() as i32;
        if left <= 0 {
            countdown.over = true;
            return Some(NextStep::StartSong);
        }

        if left < countdown.left {
            countdown.left = left;
            self.send_stage();
        }

        None
    }

    fn sing(&mut self, reading: ClockReading, mics: &[MicReading]) -> Option<NextStep> {
        let position_sec = self.position_sec(reading);
        let round = self.round.as_mut().filter(|r| !r.over)?;
        self.reading = reading;
        let rated = round.sing(position_sec, mics);
        round.over = position_sec >= round.timeline.end_sec;
        let (over, timeline) = (round.over, round.timeline);

        let due = self.last_tick_core_sec.is_none_or(|last| reading.at_core_sec - last >= MIN_TICK_SEC);
        if due || over || !rated.is_empty() {
            self.send_tick(Beats::Untold);
        }

        for phrase in rated {
            self.send(|_, screen| {
                let lane = screen.lanes.iter().position(|&singer| singer == phrase.singer)?;
                let (rating, full) = (phrase.rating, phrase.full);
                Some(GameMessage::Phrase(PhraseMessage { lane, at_sec: position_sec, rating, full }))
            });
        }

        if over {
            return Some(NextStep::StopSong);
        }

        let update = self.speed_round_core_sec.is_none_or(|last| reading.at_core_sec - last >= SPEED_ROUND_UPDATE_SEC);
        if self.mode != PlaybackMode::SpeedRound || timeline.length_sec() <= 0.0 || !update {
            return None;
        }

        self.speed_round_core_sec = Some(reading.at_core_sec);
        self.set_speed(speed_round_at(timeline.fraction(position_sec))).map(NextStep::SetSpeed)
    }

    // ── Messages ────────────────────────────────────────────────────────

    fn go(&mut self, event: PlaybackEvent) -> bool {
        let Some(next) = self.state.after(event, self.any_display_open()) else { return false };
        self.state = next;
        if next != PlaybackState::Score {
            self.screens.iter_mut().for_each(|s| s.sits_out = false);
        }

        if next != PlaybackState::Countdown {
            self.countdown = None;
        }

        true
    }

    fn in_song(&self) -> Option<&Round> {
        self.round.as_ref().filter(|_| matches!(self.state, PlaybackState::Playing | PlaybackState::Paused))
    }

    fn singers_now(&self) -> &[RoundSinger] {
        self.in_song().map_or(&self.singers, |r| &r.singers)
    }

    /// Game time the audience hears ([`latency_model`]).
    fn position_sec(&self, reading: ClockReading) -> f64 {
        latency_model::display_sec(reading.clock_sec, reading.output_latency_ms, self.speed.0)
    }

    fn refresh_lanes(&mut self) {
        let mut screens = std::mem::take(&mut self.screens);
        for screen in &mut screens {
            screen.lanes = lanes_of(&screen.players, self.singers_now());
        }

        self.screens = screens;
    }

    /// Before a song the displays prepare its lanes, so they get the song again (`only`: just this display).
    fn singers_changed(&mut self, only: Option<DisplayId>) {
        if self.in_song().is_none() {
            self.refresh_lanes();
            self.send(|me, screen| if only.is_none_or(|id| id == screen.id) { me.song_message(screen) } else { None });
        }
    }

    fn send(&mut self, message_for: impl Fn(&Self, &Screen) -> Option<GameMessage>) {
        let messages: Vec<_> = self.screens.iter().filter_map(|s| Some((s.id, message_for(self, s)?))).collect();
        self.messages.extend(messages);
    }

    fn send_song(&mut self) {
        self.send(Self::song_message);
    }

    /// Always true, for the methods that end with it.
    fn send_stage(&mut self) -> bool {
        self.send(|me, screen| Some(me.stage_message(screen)));
        true
    }

    fn send_still(&mut self, reading: ClockReading) -> bool {
        self.reading = reading;
        self.send_stage();
        self.send_tick(Beats::Untold);
        true
    }

    fn send_tick(&mut self, beats: Beats) {
        self.send(|me, screen| me.tick_message(screen, beats));
        self.last_tick_core_sec = Some(self.reading.at_core_sec);
        if let Some(round) = &mut self.round {
            round.all_told();
        }
    }

    fn display_message(&self, screen: &Screen) -> GameMessage {
        GameMessage::Display(DisplayMessage {
            number: screen.id.number(),
            players: screen.players.clone(),
            songbook: self.songbook.clone(),
            window_hint: !self.single_screen,
        })
    }

    fn stage_message(&self, screen: &Screen) -> GameMessage {
        GameMessage::Stage(StageMessage {
            state: if screen.sits_out { PlaybackState::Loaded } else { self.state },
            countdown: self.countdown.map_or(0, |c| c.left),
            has_video: self.has_video,
        })
    }

    fn song_message(&self, screen: &Screen) -> Option<GameMessage> {
        let song = &self.song.as_ref()?.song;
        let tracks = song.notes.as_ref()?;
        let singers = self.singers_now();
        let mut voices = tracks.clone();
        let mut lanes = Vec::with_capacity(screen.lanes.len());
        for singer in screen.lanes.iter().map(|&i| &singers[i]) {
            let both = singer.voice == duet_voices::BOTH_VOICES && tracks.len() > 1;
            if both && voices.len() == tracks.len() {
                voices.push(duet_voices::merge(tracks));
            }

            // Outside the song's voices: the nearest one, as `GameSession` does.
            let voice = if both { tracks.len() } else { usize::try_from(singer.voice).unwrap_or(0).min(tracks.len() - 1) };
            lanes.push(Lane { player: singer.player.clone(), voice, mic_delay_ms: singer.mic_delay_ms });
        }

        Some(GameMessage::Song(SongMessage {
            title: song.title.clone(),
            artist: song.artist.clone(),
            bpm: song.bpm,
            gap_ms: song.gap_ms,
            timeline: self.in_song().map(|r| r.timeline),
            voices,
            lanes,
        }))
    }

    fn tick_message(&self, screen: &Screen, beats: Beats) -> Option<GameMessage> {
        let round = self.round.as_ref()?;
        let beats_of = |(lane, &singer): (usize, &usize)| round.beats_of(singer, lane, beats == Beats::All);
        Some(GameMessage::Tick(TickMessage {
            at_core_sec: self.reading.at_core_sec,
            display_sec: self.position_sec(self.reading),
            clock_sec: self.reading.clock_sec,
            speed: self.speed.0,
            running: self.state == PlaybackState::Playing && self.reading.running,
            scores: screen.lanes.iter().map(|&singer| round.score_of(singer)).collect(),
            levels: screen.lanes.iter().map(|&singer| round.level_of(singer)).collect(),
            beats: screen.lanes.iter().enumerate().flat_map(beats_of).collect(),
        }))
    }
}

/// Only who sings: in a duet the players sitting out get no lane.
fn lanes_of(players: &[ScreenPlayer], singers: &[RoundSinger]) -> Vec<usize> {
    players.iter().filter_map(|p| singers.iter().position(|s| s.player.player_id == p.player_id)).collect()
}

fn sync_test_message(test: SyncTest) -> GameMessage {
    let SyncTest { first_click_core_sec, latency_ms } = test;
    GameMessage::SyncTest(SyncTestMessage { running: true, first_click_core_sec, latency_ms })
}

/// Three ramps across the song: each rises from 1× to 2×, then returns to 1×.
fn speed_round_at(song_fraction: f64) -> f64 {
    let phase = (song_fraction.clamp(0.0, 1.0) * SPEED_ROUND_CYCLES) % 1.0;
    1.0 + (SPEED_ROUND_MAX - 1.0) * phase
}
