use chrono::{DateTime, Utc};

use super::round::Round;
use super::{
    DisplayMessage, GameMessage, Lane, LyricsMessage, MicReading, NextSong, PhraseMessage, RoundSinger, ScoreGraph, ScoreMessage,
    ScreenPlayer, ScreenSettings, SongMessage, SongbookCode, StageMessage, Standing, SyncTestMessage, TickMessage,
};
use crate::game::{GameSession, LyricsHiding, NoNotes, duet_voices};
use crate::history::Performance;
use crate::playback::{PlaybackEvent, PlaybackState, skip_target};
use crate::players::PlayerConfig;
use crate::songs::Song;
use crate::timing::{SongTimeline, latency_model, speed_round};

const COUNTDOWN_FROM: i32 = 3;
/// From Play to the song.
pub const COUNTDOWN_SEC: f64 = COUNTDOWN_FROM as f64;

/// At most 60 ticks a second for the view. A little less than a sixtieth, so that a pass every 16 ms always sends one.
const MIN_TICK_SEC: f64 = 0.015;

const SPEED_ROUND_UPDATE_SEC: f64 = 0.1;

/// How far "+10 s" [`skip`](GameScreens::skip)s, in song time.
pub const SKIP_STEP_SEC: f64 = 10.0;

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

/// The game channel as the singers see it: the playback state, the 3-2-1, the round being sung, and the messages for the
/// game view. No clock and no thread of its own: while a countdown or a song runs, the app calls
/// [`advance`](Self::advance) about 60 times a second, and after every call sends what
/// [`take_messages`](Self::take_messages) gives.
///
/// A method that answers `false` was not allowed in the current state ([`PlaybackState::after`]) and changed nothing.
#[derive(Debug, Default)]
pub struct GameScreens {
    state: PlaybackState,
    /// Everyone with a microphone, by number.
    players: Vec<ScreenPlayer>,
    /// Indices into the singers, top to bottom. Fixed while a song runs.
    lanes: Vec<usize>,
    settings: ScreenSettings,
    songbook: Option<SongbookCode>,
    code_full_screen: bool,
    sync_test: Option<SyncTest>,
    has_video: bool,
    lyrics_hiding: LyricsHiding,
    hide_notes: bool,
    hide_points: bool,
    next_title: Option<String>,
    next_song: Option<NextSong>,
    tonight: Vec<Standing>,
    speed_round: bool,
    /// 3, 2, 1 before the speed round's speed drops, else 0.
    speed_drop: i32,
    speed: Speed,
    song: Option<Loaded>,
    singers: Vec<RoundSinger>,
    countdown: Option<Countdown>,
    round: Option<Round>,
    /// The players whose phone sends nothing just now.
    silent: Vec<i32>,
    /// What the score screen shows.
    score: Option<ScoreMessage>,
    /// The last one, for a view that comes up between two passes.
    reading: ClockReading,
    last_tick_core_sec: Option<f64>,
    speed_round_core_sec: Option<f64>,
    messages: Vec<GameMessage>,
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

    pub fn lyrics_hiding(&self) -> LyricsHiding {
        self.lyrics_hiding
    }

    pub fn hides_notes(&self) -> bool {
        self.hide_notes
    }

    pub fn hides_points(&self) -> bool {
        self.hide_points
    }

    pub fn is_speed_round(&self) -> bool {
        self.speed_round
    }

    /// 3, 2, 1 before the song, for the host's window; 0 when nothing is counted down.
    pub fn countdown(&self) -> i32 {
        self.countdown.map_or(0, |c| c.left)
    }

    /// 3, 2, 1 in the last real seconds before the speed round's speed drops back, for the host's window; 0 when nothing is
    /// counted down, also while paused.
    pub fn speed_drop(&self) -> i32 {
        self.speed_drop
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

    /// What to send, in this order.
    #[must_use]
    pub fn take_messages(&mut self) -> Vec<GameMessage> {
        std::mem::take(&mut self.messages)
    }

    // ── The game view ───────────────────────────────────────────────────

    /// The view is ready, or was loaded again: it gets everything once, the scores too. What was still to be sent is in it.
    pub fn tell_everything(&mut self) {
        let mut messages = vec![GameMessage::Settings(self.settings), self.display_message()];
        messages.extend(self.song_message());
        messages.push(self.lyrics_message());
        messages.extend(self.score.clone().map(GameMessage::Score));
        messages.push(self.stage_message());
        messages.extend(self.in_song().and_then(|_| self.tick_message(Beats::All)));
        messages.extend(self.sync_test.map(sync_test_message));
        self.messages = messages;
        if let Some(round) = &mut self.round {
            round.all_told();
        }
    }

    /// Who has a microphone, or their names changed. A song that runs keeps its lanes.
    pub fn set_players(&mut self, players: Vec<ScreenPlayer>) {
        if self.players != players {
            self.players = players;
            self.messages.push(self.display_message());
            self.singers_changed();
        }
    }

    /// `None`: the songbook is off.
    pub fn set_songbook(&mut self, songbook: Option<SongbookCode>) {
        if self.songbook != songbook {
            self.code_full_screen &= songbook.is_some();
            self.songbook = songbook;
            self.messages.push(self.display_message());
        }
    }

    /// The songbook's code fills the window, for guests who stand far away. Until it is switched off, the next countdown
    /// begins (never over the lyrics) or the songbook goes off. The window shows it, not the game view.
    pub fn set_code_full_screen(&mut self, full_screen: bool) {
        self.code_full_screen = full_screen && self.songbook.is_some();
    }

    pub fn code_full_screen(&self) -> bool {
        self.code_full_screen
    }

    pub fn set_settings(&mut self, settings: ScreenSettings) {
        if self.settings != settings {
            self.settings = settings;
            self.messages.push(GameMessage::Settings(settings));
        }
    }

    /// `None`: the test is over.
    pub fn set_sync_test(&mut self, test: Option<SyncTest>) {
        if self.sync_test != test {
            self.sync_test = test;
            let ended = SyncTestMessage { running: false, first_click_core_sec: None, latency_ms: 0.0 };
            self.messages.push(test.map_or(GameMessage::SyncTest(ended), sync_test_message));
        }
    }

    /// Whether a frame of the video is on the screen.
    pub fn set_has_video(&mut self, has_video: bool) {
        if std::mem::replace(&mut self.has_video, has_video) != has_video {
            self.send_stage();
        }
    }

    // ── The song ────────────────────────────────────────────────────────

    /// A song is loaded and its media ready. [`speed`](Self::speed) is 1 again, or the speed round's slow start.
    /// `media_length_sec`: as for [`SongTimeline::new`](crate::timing::SongTimeline::new).
    pub fn load(&mut self, song: Song, media_length_sec: Option<f64>) -> Result<bool, NoNotes> {
        if song.notes.as_ref().is_none_or(Vec::is_empty) {
            return Err(NoNotes);
        }

        if !self.go(PlaybackEvent::SongLoaded) {
            return Ok(false);
        }

        self.round = None;
        self.speed = self.first_speed();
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

    /// The players whose phone sends nothing just now: the ticks say it of their lanes.
    pub fn set_silent(&mut self, players: Vec<i32>) {
        self.silent = players;
    }

    /// Who sings, and which voice ([`duet_voices::singers`]). A song that runs goes on with those who started it.
    pub fn set_singers(&mut self, singers: Vec<RoundSinger>) {
        if self.singers != singers {
            self.singers = singers;
            self.singers_changed();
        }
    }

    /// Back to the start view.
    pub fn home(&mut self) -> bool {
        self.go(PlaybackEvent::Home) && self.send_stage()
    }

    /// Starts the 3-2-1. When it is over, [`advance`](Self::advance) asks for the song. In the speed round
    /// [`speed`](Self::speed) is its slow start again.
    pub fn play(&mut self, at_core_sec: f64) -> bool {
        self.go(PlaybackEvent::Play) && {
            self.round = None;
            if self.speed_round {
                self.speed = self.first_speed();
            }

            self.countdown = Some(Countdown { since_core_sec: at_core_sec, left: COUNTDOWN_FROM, over: false });
            self.send_stage()
        }
    }

    /// Nothing was sung, so no scores.
    pub fn cancel_countdown(&mut self) -> bool {
        self.go(PlaybackEvent::CountdownCancelled) && self.send_stage()
    }

    /// The media plays, at [`speed`](Self::speed): the round begins. `media_length_sec`: if it is known only now.
    pub fn start(&mut self, reading: ClockReading, media_length_sec: Option<f64>) -> bool {
        if self.state != PlaybackState::Countdown {
            return false;
        }

        let Some(loaded) = &mut self.song else { return false };
        loaded.media_length_sec = media_length_sec.or(loaded.media_length_sec);
        let Ok(mut round) = Round::new(&loaded.song, self.singers.clone(), loaded.media_length_sec) else {
            return false;
        };
        (round.session.speed, round.session.lyrics_hiding) = (self.speed.0, self.lyrics_hiding);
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

    /// Jumps ahead to game time `to_sec`, playing or paused: forward only, at most to the song's end ([`skip_target`]).
    /// The answer is where to seek the player to, `None` if that is not possible now. Call it before the player seeks; a
    /// pass in between that still has the old time does no harm. The notes jumped over count neither as missed nor in the
    /// maximum ([`GameSession::skip`]).
    #[must_use]
    pub fn skip(&mut self, reading: ClockReading, to_sec: f64) -> Option<f64> {
        let from_sec = self.position_sec(reading);
        let target_sec = self.forward_target(reading, to_sec)?;
        self.round.as_mut()?.skip(from_sec, target_sec);
        self.reading = ClockReading { clock_sec: target_sec, ..reading };
        self.speed_round_core_sec = None;
        self.send_song();
        self.send_tick(Beats::All);
        Some(target_sec)
    }

    /// Where "Skip to lyrics" goes now, for [`skip`](Self::skip); `None` when nobody is in a long intro or break.
    pub fn lyrics_skip_target(&self, reading: ClockReading) -> Option<f64> {
        let target_sec = self.in_song()?.session.lyrics_skip_target(self.position_sec(reading))?;
        self.forward_target(reading, target_sec)
    }

    fn forward_target(&self, reading: ClockReading, to_sec: f64) -> Option<f64> {
        skip_target(reading.clock_sec, to_sec, self.in_song()?.timeline.end_sec)
    }

    /// The host's Stop, a fault, or what [`NextStep::StopSong`] asks for: the scores.
    pub fn stop(&mut self, reading: ClockReading) -> bool {
        self.end(reading, false)
    }

    /// The same when the media has ended by itself, perhaps before the notes did: the song was sung through.
    pub fn media_ended(&mut self, reading: ClockReading) -> bool {
        self.end(reading, true)
    }

    fn end(&mut self, reading: ClockReading, media_ended: bool) -> bool {
        let (before, position_sec) = (self.state, self.position_sec(reading));
        self.go(PlaybackEvent::Stop) && {
            if let Some(round) = &mut self.round {
                round.end(before, media_ended, position_sec);
            }

            let nobody = ScoreMessage {
                tonight: Vec::new(),
                next: None,
                at_core_sec: reading.at_core_sec,
                rows: Vec::new(),
                graph: ScoreGraph::default(),
                stopped_at_sec: None,
                skipped_notes: false,
                speed: self.speed.0,
                counts_as_play: false,
            };
            let mut score = self.round.as_ref().map_or(nobody, |r| r.score(reading.at_core_sec, position_sec, reading.clock_sec));
            score.tonight.clone_from(&self.tonight);
            score.next.clone_from(&self.next_song);
            self.messages.push(GameMessage::Score(score.clone()));
            self.score = Some(score);
            self.send_stage()
        }
    }

    /// The song on the score screen, to be recorded. Call it when [`PerformanceTracker`] says so.
    /// The names are those of the players when the round began.
    ///
    /// [`PerformanceTracker`]: crate::history::PerformanceTracker
    pub fn performance(&self, started_at_utc: DateTime<Utc>, session_id: Option<i64>) -> Option<Performance> {
        self.round.as_ref().filter(|_| self.state == PlaybackState::Score)?.performance(started_at_utc, session_id)
    }

    /// A party rule: kept from song to song.
    pub fn set_lyrics_hiding(&mut self, hiding: LyricsHiding) {
        if std::mem::replace(&mut self.lyrics_hiding, hiding) == hiding {
            return;
        }

        if let Some(round) = &mut self.round {
            round.session.lyrics_hiding = hiding;
        }

        self.messages.push(self.lyrics_message());
    }

    /// Blind mode (D24), a party rule like [`set_lyrics_hiding`](Self::set_lyrics_hiding): the notes are not drawn.
    /// Scoring does not change.
    pub fn set_hide_notes(&mut self, hide: bool) {
        if std::mem::replace(&mut self.hide_notes, hide) != hide {
            self.tell_song_again();
        }
    }

    /// Blind mode (D24): the points are shown only at the end. Scoring does not change.
    pub fn set_hide_points(&mut self, hide: bool) {
        if std::mem::replace(&mut self.hide_points, hide) != hide {
            self.tell_song_again();
        }
    }

    /// The app supplies the open session again after recording the song.
    pub fn set_tonight(&mut self, tonight: Vec<Standing>) {
        if self.tonight == tonight {
            return;
        }
        self.tonight = tonight;
        if let Some(score) = &mut self.score {
            score.tonight.clone_from(&self.tonight);
            self.messages.push(GameMessage::Score(score.clone()));
        }
    }

    /// The queue lives in the app. Emits only changes, preserving the original score time.
    pub fn set_next(&mut self, next: Option<NextSong>) {
        if self.next_song != next {
            self.set_next_title(next.as_ref().map(|song| song.title.clone()));
            self.next_song = next;
        }
        if let Some(score) = &mut self.score
            && score.next != self.next_song
        {
            score.next.clone_from(&self.next_song);
            self.messages.push(GameMessage::Score(score.clone()));
        }
    }

    /// The title of the next song in the queue; `None`: the queue is empty.
    pub fn set_next_title(&mut self, title: Option<String>) {
        if self.next_title != title {
            self.next_title = title;
            self.tell_song_again();
        }
    }

    /// The [`speed_round`], a party rule: kept from song to song, with any [`LyricsHiding`]. Nobody else sets the speed
    /// meanwhile. The new speed, if it changed: on, the round's at this point of the song (its slow start before the
    /// song); off, 1.
    pub fn set_speed_round(&mut self, on: bool) -> Option<f64> {
        if std::mem::replace(&mut self.speed_round, on) == on {
            return None;
        }

        self.speed_round_core_sec = None;
        if !on {
            self.set_speed_drop(0);
        }

        let in_song = self.in_song().filter(|_| on).map(|round| round.timeline);
        let speed = in_song.map(|timeline| speed_round::speed_at(timeline, self.position_sec(self.reading)));
        self.change_speed(speed.unwrap_or(self.first_speed().0))
    }

    /// 0.5 to 2; the new speed, if it changed. Not in the speed round.
    pub fn set_speed(&mut self, speed: f64) -> Option<f64> {
        if self.speed_round { None } else { self.change_speed(speed) }
    }

    fn change_speed(&mut self, speed: f64) -> Option<f64> {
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
            if let Some(lane) = self.lanes.iter().position(|&singer| singer == phrase.singer) {
                let (rating, full) = (phrase.rating, phrase.full);
                self.messages.push(GameMessage::Phrase(PhraseMessage { lane, at_sec: position_sec, rating, full }));
            }
        }

        if over {
            return Some(NextStep::StopSong);
        }

        let update = self.speed_round_core_sec.is_none_or(|last| reading.at_core_sec - last >= SPEED_ROUND_UPDATE_SEC);
        if !self.speed_round || timeline.length_sec() <= 0.0 || !update {
            return None;
        }

        self.speed_round_core_sec = Some(reading.at_core_sec);
        self.set_speed_drop(speed_round::warning_at(timeline, position_sec));
        self.change_speed(speed_round::speed_at(timeline, position_sec)).map(NextStep::SetSpeed)
    }

    fn first_speed(&self) -> Speed {
        if self.speed_round { Speed(speed_round::START_SPEED) } else { Speed::default() }
    }

    fn set_speed_drop(&mut self, number: i32) {
        if std::mem::replace(&mut self.speed_drop, number) != number {
            self.send_stage();
        }
    }

    // ── Messages ────────────────────────────────────────────────────────

    fn go(&mut self, event: PlaybackEvent) -> bool {
        let Some(next) = self.state.after(event) else { return false };
        self.state = next;
        if next != PlaybackState::Score {
            self.score = None;
        }

        if next != PlaybackState::Countdown {
            self.countdown = None;
        }

        if matches!(next, PlaybackState::Countdown | PlaybackState::Playing) {
            self.code_full_screen = false;
        }

        // After a pause the next pass counts again.
        if next != PlaybackState::Playing {
            (self.speed_drop, self.speed_round_core_sec) = (0, None);
        }

        true
    }

    fn in_song(&self) -> Option<&Round> {
        self.round.as_ref().filter(|_| self.state.can_skip())
    }

    fn singers_now(&self) -> &[RoundSinger] {
        self.in_song().map_or(&self.singers, |r| &r.singers)
    }

    /// Game time the audience hears ([`latency_model`]).
    fn position_sec(&self, reading: ClockReading) -> f64 {
        latency_model::display_sec(reading.clock_sec, reading.output_latency_ms, self.speed.0)
    }

    fn refresh_lanes(&mut self) {
        self.lanes = lanes_of(&self.players, self.singers_now());
    }

    /// Before a song the view prepares its lanes, so it gets the song again.
    fn singers_changed(&mut self) {
        if self.in_song().is_none() {
            self.refresh_lanes();
            self.send_song();
        }
    }

    fn send_song(&mut self) {
        self.messages.extend(self.song_message());
    }

    /// The view forgets what was sung with every song message, so in the middle of a song it is told that as well.
    fn tell_song_again(&mut self) {
        self.send_song();
        if self.in_song().is_some() {
            self.send_tick(Beats::All);
        }
    }

    /// Always true, for the methods that end with it.
    fn send_stage(&mut self) -> bool {
        self.messages.push(self.stage_message());
        true
    }

    fn send_still(&mut self, reading: ClockReading) -> bool {
        self.reading = reading;
        self.send_stage();
        self.send_tick(Beats::Untold);
        true
    }

    fn send_tick(&mut self, beats: Beats) {
        self.messages.extend(self.tick_message(beats));
        self.last_tick_core_sec = Some(self.reading.at_core_sec);
        if let Some(round) = &mut self.round {
            round.all_told();
        }
    }

    fn display_message(&self) -> GameMessage {
        GameMessage::Display(DisplayMessage { players: self.players.clone(), songbook: self.songbook.clone() })
    }

    fn lyrics_message(&self) -> GameMessage {
        GameMessage::Lyrics(LyricsMessage { hiding: self.lyrics_hiding })
    }

    fn stage_message(&self) -> GameMessage {
        GameMessage::Stage(StageMessage {
            state: self.state,
            countdown: self.countdown(),
            speed_drop: self.speed_drop,
            has_video: self.has_video,
        })
    }

    fn song_message(&self) -> Option<GameMessage> {
        let song = &self.song.as_ref()?.song;
        let tracks = song.notes.as_ref()?;
        let singers = self.singers_now();
        let mut voices = tracks.clone();
        let mut lanes = Vec::with_capacity(self.lanes.len());
        for singer in self.lanes.iter().map(|&i| &singers[i]) {
            let both = singer.voice == duet_voices::BOTH_VOICES && tracks.len() > 1;
            if both && voices.len() == tracks.len() {
                voices.push(duet_voices::merge(tracks));
            }

            // Outside the song's voices: the nearest one, as `GameSession` does.
            let voice = if both { tracks.len() } else { usize::try_from(singer.voice).unwrap_or(0).min(tracks.len() - 1) };
            let voice_name = if tracks.len() > 1 { song.voice_name(voice).map(str::to_owned) } else { None };
            lanes.push(Lane { player: singer.player.clone(), voice, voice_name, mic_delay_ms: singer.mic_delay_ms });
        }

        Some(GameMessage::Song(SongMessage {
            title: song.title.clone(),
            artist: song.artist.clone(),
            bpm: song.bpm,
            gap_ms: song.gap_ms,
            timeline: self.in_song().map(|r| r.timeline),
            voices,
            lanes,
            hide_notes: self.hide_notes,
            hide_points: self.hide_points,
            next_title: self.next_title.clone(),
        }))
    }

    fn tick_message(&self, beats: Beats) -> Option<GameMessage> {
        let round = self.round.as_ref()?;
        let beats_of = |(lane, &singer): (usize, &usize)| round.beats_of(singer, lane, beats == Beats::All);
        let is_silent = |&singer: &usize| self.silent.contains(&round.singers[singer].player.player_id);
        Some(GameMessage::Tick(TickMessage {
            at_core_sec: self.reading.at_core_sec,
            display_sec: self.position_sec(self.reading),
            clock_sec: self.reading.clock_sec,
            speed: self.speed.0,
            running: self.state == PlaybackState::Playing && self.reading.running,
            scores: self.lanes.iter().map(|&singer| round.score_of(singer)).collect(),
            levels: self.lanes.iter().map(|&singer| round.level_of(singer)).collect(),
            silent: self.lanes.iter().enumerate().filter(|(_, s)| is_silent(s)).map(|(lane, _)| lane).collect(),
            beats: self.lanes.iter().enumerate().flat_map(beats_of).collect(),
        }))
    }
}

/// Only who sings: in a duet the players sitting out get no lane.
///
/// By number; but in a duet the singers of one part are together, for the words are between the lanes (docs/ui, rule 2),
/// each part's nearest to its own singers: the part with more of them first, and where it also has a lane below the words,
/// the other part's lane is above that one. More than four singers stand in rows of two, which the view works out: always by
/// number.
fn lanes_of(players: &[ScreenPlayer], singers: &[RoundSinger]) -> Vec<usize> {
    let mut lanes: Vec<usize> =
        players.iter().filter_map(|p| singers.iter().position(|s| s.player.player_id == p.player_id)).collect();
    if lanes.len() > PlayerConfig::ALWAYS_THERE as usize {
        return lanes;
    }
    let Some(first) = lanes.first().map(|&lane| singers[lane].voice) else { return lanes };
    let of_first = lanes.iter().filter(|&&lane| singers[lane].voice == first).count();
    let first_is_on_top = 2 * of_first >= lanes.len();
    lanes.sort_by_key(|&lane| (singers[lane].voice == first) != first_is_on_top);
    let above = lanes.len().div_ceil(2);
    lanes[above..].sort_by_key(|&lane| (singers[lane].voice == first) == first_is_on_top);
    lanes
}

fn sync_test_message(test: SyncTest) -> GameMessage {
    let SyncTest { first_click_core_sec, latency_ms } = test;
    GameMessage::SyncTest(SyncTestMessage { running: true, first_click_core_sec, latency_ms })
}
