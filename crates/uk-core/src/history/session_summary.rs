use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::{Performance, SingerResult};
use crate::casing::cmp_ignore_case;

/// Who sang which song, and how well.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BestResult {
    pub singer: SingerResult,
    /// An index into [`SessionSummary::songs`].
    pub song_index: usize,
}

/// A person's line in a session's summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SingerStats {
    /// [`SingerResult::person_key`].
    pub person_key: String,
    /// The name as last sung under.
    pub display_name: String,
    /// Songs they sang in it, stopped ones included.
    pub songs: usize,
    /// Mean score share (0–1) of their plays.
    pub average: Option<f64>,
    /// Best score share (0–1) in a play.
    pub best: Option<f64>,
}

/// What a session's summary shows. Scores are the score screen's percentage ([`SingerResult::share`]), which compares
/// across songs; averages and best scores take plays only ([`Performance::counts_as_play`]).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummary {
    /// In the order sung.
    pub songs: Vec<Performance>,
    /// Highest share of any play; ties go to more points, then to the earlier song.
    pub best: Option<BestResult>,
    /// Best average first; singers without a play last, then by songs sung.
    pub singers: Vec<SingerStats>,
}

impl SessionSummary {
    pub fn of<'a>(songs: impl IntoIterator<Item = &'a Performance>) -> Self {
        let mut songs: Vec<Performance> = songs.into_iter().cloned().collect();
        songs.sort_by_key(|p| p.started_at_utc);
        Self { best: best_of(&songs), singers: singers_of(&songs), songs }
    }
}

fn best_of(songs: &[Performance]) -> Option<BestResult> {
    let mut best: Option<(f64, i32, BestResult)> = None;
    for (song_index, song) in songs.iter().enumerate() {
        for singer in song.counted_singers() {
            let result = (singer.share().unwrap_or(0.0), singer.score);
            if best.as_ref().is_none_or(|(share, score, _)| result > (*share, *score)) {
                best = Some((result.0, result.1, BestResult { singer: singer.clone(), song_index }));
            }
        }
    }

    best.map(|(_, _, best)| best)
}

fn singers_of(songs: &[Performance]) -> Vec<SingerStats> {
    struct Person {
        stats: SingerStats,
        last_song: usize,
        shares: Vec<f64>,
    }

    let mut people: Vec<Person> = Vec::new();
    let mut places: HashMap<String, usize> = HashMap::new();
    for (i, song) in songs.iter().enumerate() {
        for singer in song.heard() {
            let person_key = singer.person_key();
            let place = *places.entry(person_key.clone()).or_insert(people.len());
            if place == people.len() {
                let stats = SingerStats { person_key, display_name: String::new(), songs: 0, average: None, best: None };
                people.push(Person { stats, last_song: usize::MAX, shares: Vec::new() });
            }

            let person = &mut people[place];
            person.stats.display_name = singer.display_name();
            // Two players with one name sang it once.
            if std::mem::replace(&mut person.last_song, i) != i {
                person.stats.songs += 1;
            }

            person.shares.extend(singer.share().filter(|_| song.counts_as_play()));
        }
    }

    let mut singers: Vec<SingerStats> = people
        .into_iter()
        .map(|Person { stats, shares, .. }| SingerStats {
            average: (!shares.is_empty()).then(|| shares.iter().sum::<f64>() / shares.len() as f64),
            best: shares.iter().copied().reduce(f64::max),
            ..stats
        })
        .collect();
    singers.sort_by(|a, b| {
        let average = |s: &SingerStats| s.average.unwrap_or(-1.0);
        average(b)
            .total_cmp(&average(a))
            .then_with(|| b.songs.cmp(&a.songs))
            .then_with(|| cmp_ignore_case(&a.display_name, &b.display_name))
    });
    singers
}
