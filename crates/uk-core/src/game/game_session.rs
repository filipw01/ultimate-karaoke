use std::cmp::Reverse;
use std::fmt;

use serde::{Deserialize, Serialize};

use super::{Difficulty, LyricsHiding, PitchTick, PlayerScorer, duet_voices};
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
    /// This singer's own pitch tolerance, fixed for the song.
    pub difficulty: Difficulty,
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
    players: Vec<(GamePlayer, PlayerScorer)>,
    last_beat: i32,
    skipped_sec: f64,
    skipped_notes: bool,
    /// How much of the lyrics the displays hide. The host can change it while the song plays.
    pub lyrics_hiding: LyricsHiding,
    /// Playback speed (1 = normal, 0.5 = half, to practise). The mic delay is real time: slowed down it covers less of
    /// the song.
    pub speed: f64,
}

impl GameSession {
    /// "Skip to the lyrics" lands this long before the next phrase: the lane and the lyrics' lead-in bar show a phrase 3 s
    /// before it is sung, so the singers see it at once.
    pub const LYRICS_LEAD_SEC: f64 = 3.0;

    /// "Skip to the lyrics" is offered only when it saves this much — a long intro or break, not a breath.
    pub const MIN_LYRICS_SKIP_SEC: f64 = 5.0;

    pub fn new(song: Song, players: &[GamePlayer]) -> Result<Self, NoNotes> {
        let tracks = song.notes.as_deref().filter(|t| !t.is_empty()).ok_or(NoNotes)?;
        let last_beat = tracks.iter().map(|t| t.lines.last().map_or(0, |l| l.end_beat())).max().unwrap_or(0);
        let scorer = |p: &GamePlayer| PlayerScorer::new(p.player_id, sung_track(tracks, p.track_index), p.difficulty);
        let players = players.iter().map(|p| (*p, scorer(p))).collect();
        Ok(Self {
            song,
            players,
            last_beat,
            skipped_sec: 0.0,
            skipped_notes: false,
            lyrics_hiding: LyricsHiding::None,
            speed: 1.0,
        })
    }

    pub fn song(&self) -> &Song {
        &self.song
    }

    /// The difficulty this player sings the song on (the score screen names it).
    pub fn difficulty_of(&self, player_id: i32) -> Option<Difficulty> {
        self.player(player_id).map(|(player, _)| player.difficulty)
    }

    /// The voice a player sings: [`GamePlayer::track_index`].
    pub fn voice_of(&self, player_id: i32) -> Option<i32> {
        self.player(player_id).map(|(player, _)| player.track_index)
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

    /// The host jumped ahead. What lies between is out of reach for each player: neither scored nor counted in their
    /// maximum.
    ///
    /// - `from_position_sec`: the display time when it happened (each player's mic had been scored up to their
    ///   [`sung_beat_at`](Self::sung_beat_at) it).
    /// - `to_position_sec`: where the music went on — the first moment the singers hear again.
    pub fn skip(&mut self, from_position_sec: f64, to_position_sec: f64) {
        let (from_beat, to_beat) = (self.beat_at(from_position_sec), self.beat_at(to_position_sec));
        if to_position_sec > from_position_sec {
            self.skipped_sec += to_position_sec - from_position_sec;
            let mut notes = self.song.notes.iter().flatten().flat_map(NoteTrack::all_notes);
            self.skipped_notes |= notes.any(|n| f64::from(n.start_beat) < to_beat && f64::from(n.end_beat()) > from_beat);
        }

        for (player, scorer) in &mut self.players {
            scorer.skip(from_beat - mic_delay_beats(player, self.song.bpm, self.speed), to_beat);
        }
    }

    /// Seconds of the song the host jumped over: not sung, so not to be counted as sung.
    pub fn skipped_sec(&self) -> f64 {
        self.skipped_sec
    }

    /// A jump went over notes of the song (any voice, sung or not): then it was not
    /// [`sung_through`](crate::playback::sung_through). Jumping over an intro or a break does not count.
    pub fn skipped_notes(&self) -> bool {
        self.skipped_notes
    }

    /// The host jumped over notes of at least one player (the score screen says those do not count).
    pub fn has_skipped_notes(&self) -> bool {
        self.players.iter().any(|(_, scorer)| scorer.has_skipped_notes())
    }

    /// Where "Skip to the lyrics" goes from display time `position_sec`: [`LYRICS_LEAD_SEC`](Self::LYRICS_LEAD_SEC) before
    /// the next phrase of a voice being sung (every voice when nobody sings). `None` while a phrase is being sung — until
    /// each singer's mic has delivered its last note, so a skip never cuts it —, after the last phrase, or when the jump
    /// would save less than [`MIN_LYRICS_SKIP_SEC`](Self::MIN_LYRICS_SKIP_SEC).
    pub fn lyrics_skip_target(&self, position_sec: f64) -> Option<f64> {
        let beat = self.beat_at(position_sec);
        // Each sung voice with how far its singer's mic has been scored.
        let mut voices: Vec<(&NoteTrack, f64)> = self
            .players
            .iter()
            .map(|(p, scorer)| (scorer.track(), beat - mic_delay_beats(p, self.song.bpm, self.speed)))
            .collect();
        if voices.is_empty() {
            voices = self.song.notes.iter().flatten().map(|track| (track, beat)).collect();
        }

        let next_beats: Vec<f64> = voices
            .iter()
            .filter_map(|(track, sung_beat)| {
                track.lines.iter().find(|l| !l.notes.is_empty() && f64::from(l.end_beat()) > *sung_beat)
            })
            .map(|line| f64::from(line.first_note_beat()))
            .collect();
        if next_beats.iter().any(|&next| next <= beat) {
            return None;
        }

        let next = next_beats.into_iter().reduce(f64::min)?;
        let target = beat_math::seconds_at(next, self.song.bpm, self.song.gap_ms) - Self::LYRICS_LEAD_SEC;
        (target - position_sec >= Self::MIN_LYRICS_SKIP_SEC).then_some(target)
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
