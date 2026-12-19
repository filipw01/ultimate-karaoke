//! The contract with the view: `packages/game-view/src/messages.ts` has the same types. Change both together.
//!
//! Two times: **core time** (`…_core_sec`) is the app's own steady clock; **song time** is in seconds of the song, 0 = its
//! audio starts.

use serde::ser::SerializeSeq;
use serde::{Deserialize, Serialize, Serializer};

use super::qr_modules;
use crate::game::{Difficulty, LyricsHiding};
use crate::history::ScoreTrend;
use crate::playback::PlaybackState;
use crate::players::{MicMark, PlayerConfig};
use crate::songs::NoteTrack;
use crate::timing::SongTimeline;

/// What the game view is told. JSON with the message's name as `type`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum GameMessage {
    Settings(ScreenSettings),
    Display(DisplayMessage),
    Song(SongMessage),
    Lyrics(LyricsMessage),
    Stage(StageMessage),
    Tick(TickMessage),
    Phrase(PhraseMessage),
    Score(ScoreMessage),
    SyncTest(SyncTestMessage),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenPlayer {
    pub player_id: i32,
    /// Who sings: the one who holds the microphone, else the microphone's name ([`PlayerConfig::screen_name`]).
    pub name: String,
    /// The microphone's name, "Microphone 1" … when it has none ([`PlayerConfig::mic_label`]).
    pub mic_name: String,
    /// A [`MicColor`](crate::players::MicColor) key.
    pub color: String,
    pub mark: MicMark,
    /// [`PlayerConfig::singer_name`]: whose points they are when the round begins with this player. Not sent.
    #[serde(skip)]
    pub singer_name: Option<String>,
    /// [`PlayerConfig::mic_name`] as given, for the history. Not sent.
    #[serde(skip)]
    pub given_mic_name: Option<String>,
}

impl ScreenPlayer {
    pub fn new(player: &PlayerConfig) -> Self {
        Self {
            player_id: player.id,
            name: player.screen_name(),
            mic_name: player.mic_label(),
            color: player.mic_color().key().to_owned(),
            mark: player.mark,
            singer_name: player.singer_name.clone(),
            given_mic_name: player.mic_name.clone(),
        }
    }
}

/// The look of the note bars.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoteBarStyle {
    /// Light, see-through bars — good on dark videos.
    White,
    /// Dark, see-through bars — good on bright videos.
    #[default]
    Black,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenSettings {
    pub note_bar_style: NoteBarStyle,
    pub hide_grid_lines: bool,
    /// For slow computers: no glows, stars, sparkles or shimmer.
    pub reduce_effects: bool,
}

/// The songbook's address for the guests' phones.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SongbookCode {
    /// [`qr_modules`].
    pub qr: Vec<Vec<bool>>,
    /// What guests must type, if anything.
    pub pin: Option<String>,
}

impl SongbookCode {
    pub fn new(guest_url: &str, pin: Option<String>) -> Option<Self> {
        Some(Self { qr: qr_modules(guest_url)?, pin })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayMessage {
    /// Everyone with a microphone, for the start view and "get ready".
    pub players: Vec<ScreenPlayer>,
    /// `None`: the songbook is off.
    pub songbook: Option<SongbookCode>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SongMessage {
    pub title: String,
    pub artist: String,
    pub bpm: f64,
    pub gap_ms: f64,
    pub timeline: Option<SongTimeline>,
    /// The song's voices. For a single singer of a duet there is one more: both merged.
    pub voices: Vec<NoteTrack>,
    /// Who sings, top to bottom. Empty: lyrics without notes.
    pub lanes: Vec<Lane>,
    /// Blind mode (D24): the notes are not drawn; the song is scored as usual.
    pub hide_notes: bool,
    /// Blind mode (D24): the points are shown only at the end.
    pub hide_points: bool,
    /// The title of the next song in the queue, for "then …"; `None`: none.
    pub next_title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lane {
    #[serde(flatten)]
    pub player: ScreenPlayer,
    /// Index into the message's `voices`.
    pub voice: usize,
    /// Full chart description. Solo and merged lanes have no single duet part.
    pub voice_name: Option<String>,
    pub mic_delay_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsMessage {
    /// Which words are hidden: [`lyrics_mask`](crate::game::lyrics_mask).
    pub hiding: LyricsHiding,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StageMessage {
    pub state: PlaybackState,
    /// 3, 2, 1 during the countdown, else 0.
    pub countdown: i32,
    /// 3, 2, 1 in the speed round before the speed drops back to
    /// [`START_SPEED`](crate::timing::speed_round::START_SPEED), else 0.
    pub speed_drop: i32,
    /// A frame of the video is on the screen. Until then the picture is drawn.
    pub has_video: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TickMessage {
    /// When the two positions were read.
    pub at_core_sec: f64,
    /// What the audience hears now ([`latency_model::display_sec`](crate::timing::latency_model::display_sec)).
    pub display_sec: f64,
    /// The player's clock, for elapsed and remaining.
    pub clock_sec: f64,
    pub speed: f64,
    pub running: bool,
    /// Per lane.
    pub scores: Vec<i32>,
    /// Per lane: 0 at the gate, 1 at full ([`mic_activity::level`](crate::players::mic_activity::level)).
    pub levels: Vec<f64>,
    /// What changed since the last tick; all beats so far in the first one after `song`.
    #[serde(serialize_with = "four_numbers_each")]
    pub beats: Vec<SungBeat>,
}

/// A beat somebody sang. In JSON four numbers: lane, beat, 1 right or 0 wrong, row pitch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SungBeat {
    pub lane: usize,
    pub beat: i32,
    pub correct: bool,
    /// [`PitchTick::row_pitch`](crate::game::PitchTick::row_pitch).
    pub row_pitch: f64,
}

fn four_numbers_each<S: Serializer>(beats: &[SungBeat], serializer: S) -> Result<S::Ok, S::Error> {
    let mut numbers = serializer.serialize_seq(Some(beats.len() * 4))?;
    for sung in beats {
        numbers.serialize_element(&sung.lane)?;
        numbers.serialize_element(&sung.beat)?;
        numbers.serialize_element(&i32::from(sung.correct))?;
        numbers.serialize_element(&sung.row_pitch)?;
    }

    numbers.end()
}

/// A phrase that was good enough for a word, or full.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhraseMessage {
    pub lane: usize,
    /// Song time, as the tick's `display_sec`.
    pub at_sec: f64,
    /// [`phrase_rating::rate`](crate::game::phrase_rating::rate).
    pub rating: i32,
    /// Every beat right: the stars burst.
    pub full: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreMessage {
    /// When the bars start to grow.
    pub at_core_sec: f64,
    /// All players of the song, by number.
    pub rows: Vec<ScoreRow>,
    /// How long it was sung, if it was stopped early.
    pub stopped_at_sec: Option<f64>,
    /// The DJ jumped over notes of somebody: they do not count.
    pub skipped_notes: bool,
    pub speed: f64,
    /// [`Performance::counts_as_play`](crate::history::Performance::counts_as_play).
    pub counts_as_play: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreRow {
    #[serde(flatten)]
    pub player: ScreenPlayer,
    /// What they sang on: players may differ.
    pub difficulty: Difficulty,
    pub score: i32,
    /// The most this player could have had until the end or the stop, without what was skipped.
    pub possible_score: i32,
    /// [`podium::places`](crate::game::podium::places).
    pub place: usize,
    /// `None` until the song is recorded: then the message comes again with it.
    pub trend: Option<ScoreTrend>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncTestMessage {
    pub running: bool,
    /// `None`: no click yet.
    pub first_click_core_sec: Option<f64>,
    pub latency_ms: f64,
}
