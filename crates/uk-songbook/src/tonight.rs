//! Tonight on the phones (step S3): who sang how much, and every song with its points. The evening starts with its first
//! song; nobody opens or closes it on a phone.

use std::collections::HashMap;

use serde::Serialize;

use crate::{PhoneSession, PhoneSessionSong, PhoneSessionSummary};

/// What the phones show under Tonight.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TonightScores {
    /// `None`: nothing was sung yet.
    pub session: Option<PhoneSession>,
    /// The most points first.
    pub singers: Vec<TonightSinger>,
    /// The latest first.
    pub songs: Vec<PhoneSessionSong>,
}

/// One singer's evening. Somebody nobody named is their microphone, `mic`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TonightSinger {
    pub name: Option<String>,
    /// The microphone of a singer without a name.
    pub mic: Option<i32>,
    pub score: i64,
    pub songs: usize,
}

impl TonightScores {
    pub fn of(summary: Option<PhoneSessionSummary>) -> Self {
        let Some(summary) = summary else { return Self::default() };
        let mut singers: Vec<TonightSinger> = Vec::new();
        let mut at: HashMap<(Option<String>, Option<i32>), usize> = HashMap::new();
        for score in summary.songs.iter().flat_map(|song| &song.singers) {
            let key = match &score.name {
                Some(name) => (Some(name.to_lowercase()), None),
                None => (None, Some(score.player_id)),
            };
            let index = *at.entry(key).or_insert_with(|| {
                let mic = score.name.is_none().then_some(score.player_id);
                singers.push(TonightSinger { name: score.name.clone(), mic, score: 0, songs: 0 });
                singers.len() - 1
            });
            singers[index].score += i64::from(score.score);
            singers[index].songs += 1;
        }
        singers.sort_by_key(|singer| std::cmp::Reverse(singer.score));
        let mut songs = summary.songs;
        songs.reverse();
        Self { session: Some(summary.session), singers, songs }
    }
}
