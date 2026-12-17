use std::cmp::Reverse;
use std::fmt;

use serde::{Deserialize, Serialize};

use super::{Difficulty, PitchTick, PlaybackMode, PlayerScorer, duet_voices};
use crate::songs::{NoteTrack, Song};
use crate::timing::beat_math;

/// A player taking part in one song.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GamePlayer {
    /// 1–4.
    pub player_id: i32,
    /// Which [`NoteTrack`] the player sings (0 for solo songs; duet P2 = 1; [`duet_voices::BOTH_VOICES`] = a single
    /// singer of a duet, both voices merged).
    pub track_index: i32,
    /// Round-trip mic latency; the sample is matched against the beat this many ms earlier.
    pub mic_delay_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Standing {
    pub player_id: i32,
    pub score: i32,
    pub max_score: i32,
}

/// A song can only be sung once its notes are loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoNotes;

impl fmt::Display for NoNotes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the song has no notes loaded")
    }
}

impl std::error::Error for NoNotes {}

/// One song's live scoring: owns a [`PlayerScorer`] per player and turns (clock position, current mic notes) into
/// [`PitchTick`]s. Pure: the caller supplies time and pitches, so it is fully testable.
#[derive(Debug, Clone)]
pub struct GameSession {
    song: Song,
    difficulty: Difficulty,
    players: Vec<(GamePlayer, PlayerScorer)>,
    last_beat: i32,
    /// Live display mode. DJs can change it while the song is playing.
    pub mode: PlaybackMode,
    /// Playback speed (1 = normal, 0.5 = half, to practise). The mic delay is real time: slowed down it covers less of
    /// the song.
    pub speed: f64,
}

impl GameSession {
    pub fn new(song: Song, players: &[GamePlayer], difficulty: Difficulty) -> Result<Self, NoNotes> {
        let tracks = song.notes.as_deref().filter(|t| !t.is_empty()).ok_or(NoNotes)?;
        let last_beat = tracks.iter().map(|t| t.lines.last().map_or(0, |l| l.end_beat())).max().unwrap_or(0);
        let players =
            players.iter().map(|&p| (p, PlayerScorer::new(p.player_id, sung_track(tracks, p.track_index), difficulty))).collect();
        Ok(Self { song, difficulty, players, last_beat, mode: PlaybackMode::Normal, speed: 1.0 })
    }

    pub fn song(&self) -> &Song {
        &self.song
    }

    pub fn difficulty(&self) -> Difficulty {
        self.difficulty
    }

    pub fn player_ids(&self) -> impl Iterator<Item = i32> {
        self.players.iter().map(|(p, _)| p.player_id)
    }

    /// `None` for a player who does not sing this song.
    pub fn scorer(&self, player_id: i32) -> Option<&PlayerScorer> {
        self.player(player_id).map(|(_, scorer)| scorer)
    }

    pub fn track_of(&self, player_id: i32) -> Option<&NoteTrack> {
        self.scorer(player_id).map(PlayerScorer::track)
    }

    /// Song beat at a game time (undelayed; what the beamer draws).
    pub fn beat_at(&self, position_sec: f64) -> f64 {
        beat_math::beat_at(position_sec, self.song.bpm, self.song.gap_ms)
    }

    /// One evaluation pass. `midi_of` returns the player's current smoothed MIDI note (-1 = silence). Returns one tick
    /// per player; the caller publishes them to the beamers.
    pub fn tick(&mut self, position_sec: f64, midi_of: impl Fn(i32) -> f64) -> Vec<PitchTick> {
        let beat = self.beat_at(position_sec);
        let (bpm, speed) = (self.song.bpm, self.speed);
        self.players
            .iter_mut()
            .map(|(player, scorer)| scorer.evaluate(midi_of(player.player_id), beat - mic_delay_beats(player, bpm, speed)))
            .collect()
    }

    /// The song was moved to `position_sec`: forgets what each player sang from there on.
    pub fn forget_from(&mut self, position_sec: f64) {
        let beat = self.beat_at(position_sec);
        for (player, scorer) in &mut self.players {
            scorer.forget_from((beat - mic_delay_beats(player, self.song.bpm, self.speed)).floor() as i32);
        }
    }

    /// The beat a player's mic is singing at `position_sec`: the song beat minus that player's mic delay (USDX's
    /// `MidBeatD`, per player). The scorer evaluates it and the beamer's sung fill grows up to it, so the fill edge
    /// always matches the score.
    pub fn sung_beat_at(&self, position_sec: f64, player_id: i32) -> Option<f64> {
        let (player, _) = self.player(player_id)?;
        Some(self.beat_at(position_sec) - mic_delay_beats(player, self.song.bpm, self.speed))
    }

    /// Final standings, highest first.
    pub fn standings(&self) -> Vec<Standing> {
        let mut standings: Vec<Standing> = self
            .players
            .iter()
            .map(|(p, scorer)| Standing { player_id: p.player_id, score: scorer.score(), max_score: scorer.max_score() })
            .collect();
        standings.sort_by_key(|s| Reverse(s.score));
        standings
    }

    /// The most a player could have scored by `position_sec` — up to the beat their mic had delivered
    /// ([`sung_beat_at`](Self::sung_beat_at)), since later beats were never judged. The full maximum once the song is
    /// through.
    pub fn possible_score_at(&self, position_sec: f64, player_id: i32) -> Option<i32> {
        Some(self.scorer(player_id)?.max_score_until(self.sung_beat_at(position_sec, player_id)?))
    }

    /// Last beat of the song across all tracks — playback may stop shortly after.
    pub fn last_beat(&self) -> i32 {
        self.last_beat
    }

    fn player(&self, player_id: i32) -> Option<&(GamePlayer, PlayerScorer)> {
        self.players.iter().find(|(p, _)| p.player_id == player_id)
    }
}

/// An index outside the song's tracks gives the nearest one.
fn sung_track(tracks: &[NoteTrack], track_index: i32) -> NoteTrack {
    if track_index == duet_voices::BOTH_VOICES && tracks.len() > 1 {
        return duet_voices::merge(tracks);
    }

    let index = usize::try_from(track_index).unwrap_or(0).min(tracks.len() - 1);
    tracks[index].clone()
}

fn mic_delay_beats(player: &GamePlayer, bpm: f64, speed: f64) -> f64 {
    beat_math::ms_to_beats(bpm, player.mic_delay_ms * speed)
}
