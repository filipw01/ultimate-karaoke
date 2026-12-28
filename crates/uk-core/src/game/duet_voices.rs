//! Who sings a song, and which voice (note track). Solo: everyone set up, voice 1. Duet: all players the host assigned to
//! either voice; by default the first two set up take one voice each, and of more than four everyone sings, the voices in turn. A single player sings both voices merged
//! ([`BOTH_VOICES`]).

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::players::PlayerConfig;
use crate::songs::{LyricLine, NoteTrack};

/// The singer sings both voices, merged into one track.
pub const BOTH_VOICES: i32 = -1;

/// The host's pick for a duet: one or more players may share either voice. One selected player sings both voices merged
/// ([`solo`](Self::solo)).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DuetChoice {
    pub voice1_player_ids: Vec<i32>,
    pub voice2_player_ids: Vec<i32>,
}

impl DuetChoice {
    pub fn one_each(voice1_player_id: i32, voice2_player_id: i32) -> Self {
        Self { voice1_player_ids: vec![voice1_player_id], voice2_player_ids: vec![voice2_player_id] }
    }

    /// One player sings both voices, merged.
    pub fn solo(player_id: i32) -> Self {
        Self { voice1_player_ids: vec![player_id], voice2_player_ids: Vec::new() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Singer {
    pub player_id: i32,
    /// Index of the note track, or [`BOTH_VOICES`].
    pub voice: i32,
}

/// - `available`: players set up to sing (mic, on an open display), in player order.
/// - `tracks`: voices in the song (2 = duet).
/// - `chosen`: the host's pick; ignored when a selected player is no longer set up or appears on both voices.
pub fn singers(available: &[i32], tracks: usize, chosen: Option<&DuetChoice>) -> Vec<Singer> {
    let on_voice = |ids: &[i32], voice| ids.iter().map(|&player_id| Singer { player_id, voice }).collect::<Vec<_>>();

    if tracks < 2 {
        return on_voice(available, 0);
    }

    if available.len() == 1 {
        return on_voice(available, BOTH_VOICES);
    }

    if let Some(choice) = chosen {
        let voice1 = distinct(&choice.voice1_player_ids);
        let voice2 = distinct(&choice.voice2_player_ids);
        let selected = [voice1.as_slice(), &voice2].concat();
        let possible = selected.iter().all(|id| available.contains(id)) && !voice1.iter().any(|id| voice2.contains(id));
        match selected.len() {
            0 => {}
            _ if !possible => {}
            1 => return on_voice(&selected, BOTH_VOICES),
            _ => return [on_voice(&voice1, 0), on_voice(&voice2, 1)].concat(),
        }
    }

    // Nobody chose: up to four as it always was, the first two.
    let count = if available.len() > PlayerConfig::ALWAYS_THERE as usize { available.len() } else { 2 };
    available.iter().take(count).zip([0, 1].into_iter().cycle()).map(|(&player_id, voice)| Singer { player_id, voice }).collect()
}

fn distinct(ids: &[i32]) -> Vec<i32> {
    let mut seen = HashSet::new();
    ids.iter().copied().filter(|&id| seen.insert(id)).collect()
}

/// Both voices as one track for a single singer: every phrase in time order; where a phrase of voice 2 overlaps one of
/// voice 1 (sung together), voice 1's is kept — one person cannot sing both lines.
pub fn merge(tracks: &[NoteTrack]) -> NoteTrack {
    let Some((first, others)) = tracks.split_first() else { return NoteTrack::new(0, Vec::new()) };
    let overlaps = |a: &LyricLine, b: &LyricLine| a.first_note_beat() < b.end_beat() && b.first_note_beat() < a.end_beat();
    let alone = others.iter().flat_map(|t| &t.lines).filter(|line| !first.lines.iter().any(|f| overlaps(line, f)));

    let mut lines: Vec<LyricLine> = first.lines.iter().chain(alone).cloned().collect();
    lines.sort_by_key(LyricLine::first_note_beat);
    NoteTrack::new(0, lines)
}
