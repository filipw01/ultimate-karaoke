use chrono::{DateTime, TimeDelta, Utc};
use serde::{Deserialize, Serialize};

use crate::casing::case_key;
use crate::game::{Difficulty, GameSession};
use crate::localization::text;
use crate::players::PlayerConfig;
use crate::timing::SongTimeline;

/// One singer's result in a [`Performance`], as the score screen showed it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SingerResult {
    /// 1–4.
    pub player_id: i32,
    /// [`PlayerConfig::singer_name`] when the song began; `None` = unnamed: they sang as the microphone.
    pub name: Option<String>,
    /// [`PlayerConfig::mic_name`] when the song began; `None`: it had none, or recorded before microphones had names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mic_name: Option<String>,
    /// 0 = voice 1 (every solo song), 1 = duet voice 2, [`BOTH_VOICES`](crate::game::duet_voices::BOTH_VOICES).
    pub voice: i32,
    pub score: i32,
    /// Points possible in the whole song.
    pub max_score: i32,
    /// Points possible until the song ended: `max_score` when sung through.
    pub possible_score: i32,
    /// What this singer was scored with.
    pub difficulty: Option<Difficulty>,
    /// Their mic carried a voice on at least one note ([`PlayerScorer::has_sung`](crate::game::PlayerScorer::has_sung)).
    /// `None`: recorded by a version that did not keep it.
    pub sang: Option<bool>,
}

impl SingerResult {
    /// Someone who missed every note sang, a player whose mic was only switched on did not: no 0 % for them anywhere.
    /// Older records cannot tell the two apart: 0 points count as not sung.
    pub fn took_part(&self) -> bool {
        self.sang.unwrap_or(self.score > 0)
    }

    /// The score screen's percentage as 0–1. Points differ per song, so this is what compares across songs. `None` when
    /// nothing could be scored (a voice without notes until then).
    pub fn share(&self) -> Option<f64> {
        (self.possible_score > 0).then(|| (f64::from(self.score) / f64::from(self.possible_score)).min(1.0))
    }

    /// Who sang, as a person in the history: the name, without case. An unnamed player is a person of its own; a renamed
    /// one is a new person.
    pub fn person_key(&self) -> String {
        self.name.as_deref().map_or_else(|| format!("\u{1}{}", self.player_id), case_key)
    }

    /// The name, else the microphone's ("Red, taped"), else "Microphone 1" … in the interface's language (D22).
    pub fn display_name(&self) -> String {
        let mic_label = || text::format("player.mic_name", "Microphone {0}", &[self.player_id.into()]);
        self.name.clone().or_else(|| self.mic_name.clone()).unwrap_or_else(mic_label)
    }
}

/// A song sung, from its start to its score screen, recorded whether or not a
/// [`SingingSession`](super::SingingSession) is open.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Performance {
    /// 0 until stored.
    pub id: i64,
    pub song_id: String,
    /// Kept with the title as they were: the song may leave the library later.
    pub artist: String,
    pub title: String,
    /// After the countdown.
    pub started_at_utc: DateTime<Utc>,
    /// How far it got, less what the host jumped over ([`GameSession::skipped_sec`]).
    pub sung_sec: f64,
    /// [`SongTimeline::length_sec`].
    pub length_sec: f64,
    /// [`sung_through`](crate::playback::sung_through).
    pub finished: bool,
    /// What every singer was scored with; `None` when they differed or nobody sang.
    pub difficulty: Option<Difficulty>,
    /// At the end; 1 = normal.
    pub speed: f64,
    /// The session open when the song ended.
    pub session_id: Option<i64>,
    /// Every player with a mic in the song, by number. Who of them sang: [`heard`](Self::heard).
    pub singers: Vec<SingerResult>,
}

impl Performance {
    /// What the score screen shows when the song ends at `position_sec` (what the audience hears then, as the scores were
    /// judged). `who_of`: a player's singer name and microphone name.
    pub fn of(
        game: &GameSession,
        timeline: &SongTimeline,
        position_sec: f64,
        sung_through: bool,
        started_at_utc: DateTime<Utc>,
        session_id: Option<i64>,
        who_of: impl Fn(i32) -> (Option<String>, Option<String>),
    ) -> Self {
        let mut ids: Vec<i32> = game.player_ids().collect();
        ids.sort_unstable();
        let result = |id: i32| {
            let scorer = game.scorer(id)?;
            let (name, mic_name) = who_of(id);
            Some(SingerResult {
                player_id: id,
                name: name.and_then(|name| PlayerConfig::clean_name(&name)),
                mic_name: mic_name.and_then(|name| PlayerConfig::clean_name(&name)),
                voice: game.voice_of(id)?,
                score: scorer.score(),
                max_score: scorer.max_score(),
                possible_score: game.possible_score_at(position_sec, id)?,
                difficulty: game.difficulty_of(id),
                sang: Some(scorer.has_sung()),
            })
        };
        let singers: Vec<SingerResult> = ids.into_iter().filter_map(result).collect();
        let first = singers.first().and_then(|s| s.difficulty);
        let song = game.song();
        Self {
            id: 0,
            song_id: song.id.clone(),
            artist: song.artist.clone(),
            title: song.title.clone(),
            started_at_utc,
            sung_sec: (timeline.elapsed_sec(position_sec) - game.skipped_sec()).max(0.0),
            length_sec: timeline.length_sec(),
            finished: sung_through,
            difficulty: first.filter(|_| singers.iter().all(|s| s.difficulty == first)),
            speed: game.speed,
            session_id,
            singers,
        }
    }

    /// A play: sung through, or at least half way. Plays are what the library's Plays column counts and what averages, best scores and charts are made of. A song
    /// stopped after a few seconds stays in its session's list, but a lucky first phrase is never a best score.
    pub fn counts_as_play(&self) -> bool {
        self.finished || self.sung_sec * 2.0 >= self.length_sec
    }

    /// About when it ended: its start and the time sung (pauses not counted).
    pub fn ended_at_utc(&self) -> DateTime<Utc> {
        self.started_at_utc + TimeDelta::milliseconds((self.sung_sec.max(0.0) * 1000.0) as i64)
    }

    /// The players who really sang.
    pub fn heard(&self) -> impl Iterator<Item = &SingerResult> {
        self.singers.iter().filter(|s| s.took_part())
    }

    /// The singers whose result counts for their statistics: the song was a play, they sang and could score.
    pub fn counted_singers(&self) -> impl Iterator<Item = &SingerResult> {
        self.heard().filter(|s| self.counts_as_play() && s.share().is_some())
    }
}
