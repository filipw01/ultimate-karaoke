use std::cmp::Reverse;
use std::collections::HashMap;

use chrono::TimeDelta;
use serde::{Deserialize, Serialize};

use super::Performance;
use crate::casing::cmp_ignore_case;

/// A point of a person's line.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScorePoint {
    /// x: an index into [`ScoreLines::songs`].
    pub song_index: usize,
    /// y: 0–1.
    pub share: f64,
}

/// A person's score share on every song they sang, in the order sung.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonLine {
    /// [`SingerResult::person_key`](super::SingerResult::person_key).
    pub person_key: String,
    /// The name as last sung under.
    pub display_name: String,
    /// At least one, by song.
    pub points: Vec<ScorePoint>,
}

impl PersonLine {
    pub fn average(&self) -> f64 {
        self.points.iter().map(|p| p.share).sum::<f64>() / self.points.len() as f64
    }

    pub fn best(&self) -> f64 {
        self.points.iter().map(|p| p.share).fold(0.0, f64::max)
    }

    pub fn latest(&self) -> f64 {
        self.points.last().map_or(0.0, |p| p.share)
    }
}

/// The score charts' data: the plays someone scored on, one step of the x axis each, and a line per person.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreLines {
    /// Oldest first.
    pub songs: Vec<Performance>,
    /// Most songs first, then by name.
    pub people: Vec<PersonLine>,
}

impl ScoreLines {
    /// Without sessions, a pause this long between two songs starts a new evening on the x axis; a party past midnight
    /// stays one. [`SingingSession::EVENING_IDLE`](super::SingingSession::EVENING_IDLE) is the same rule for sessions.
    pub const EVENING_BREAK: TimeDelta = TimeDelta::hours(6);

    pub fn of<'a>(history: impl IntoIterator<Item = &'a Performance>) -> Self {
        let (songs, people) = lines(history);
        Self { songs: songs.into_iter().cloned().collect(), people }
    }

    /// The song index where each evening starts: 0, then every song of another session than the one before. Songs
    /// sung outside any session start one after a pause of [`EVENING_BREAK`](Self::EVENING_BREAK) or more.
    pub fn evenings(&self) -> Vec<usize> {
        let starts = |&i: &usize| {
            let (before, song) = (&self.songs[i.saturating_sub(1)], &self.songs[i]);
            i == 0
                || match (before.session_id, song.session_id) {
                    (Some(was), Some(is)) => was != is,
                    _ => song.started_at_utc - before.started_at_utc >= Self::EVENING_BREAK,
                }
        };
        (0..self.songs.len()).filter(starts).collect()
    }
}

/// The people of [`ScoreLines`], without copying the songs.
pub(super) fn lines<'a>(history: impl IntoIterator<Item = &'a Performance>) -> (Vec<&'a Performance>, Vec<PersonLine>) {
    let mut songs: Vec<&Performance> = history.into_iter().filter(|p| p.counted_singers().next().is_some()).collect();
    songs.sort_by_key(|p| p.started_at_utc);

    let mut people: Vec<PersonLine> = Vec::new();
    let mut places: HashMap<String, usize> = HashMap::new();
    for (song_index, song) in songs.iter().enumerate() {
        for singer in song.counted_singers() {
            let Some(share) = singer.share() else { continue };
            let person_key = singer.person_key();
            let place = *places.entry(person_key.clone()).or_insert(people.len());
            if place == people.len() {
                people.push(PersonLine { person_key, display_name: String::new(), points: Vec::new() });
            }

            people[place].display_name = singer.display_name();
            people[place].points.push(ScorePoint { song_index, share });
        }
    }

    people.sort_by(|a, b| {
        let by_songs = Reverse(a.points.len()).cmp(&Reverse(b.points.len()));
        by_songs.then_with(|| cmp_ignore_case(&a.display_name, &b.display_name))
    });
    (songs, people)
}
