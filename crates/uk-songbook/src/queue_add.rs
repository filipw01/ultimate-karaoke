//! A phone adds a song to the queue with its singers (step S3, "who sings"): directly, nobody has to accept it (owner,
//! 2026-12-19).

use std::fmt;

use uk_core::players::{EveningSingers, NextSinger, PlayerConfig, Who};

use crate::MicsNow;

/// The most who sing one song with so many microphones set up: one each. Four also where there are fewer, eight at the most.
pub fn most_singers(mics: usize) -> usize {
    mics.clamp(PlayerConfig::ALWAYS_THERE as usize, PlayerConfig::MAX_PLAYERS as usize)
}

/// Who sings a song unless somebody says otherwise: everybody (owner, 2026-12-23). More than [`most_singers`]: `me`, the one
/// ordering, first, then who holds a microphone, then the others as they came. Without any names, all usable microphones.
pub fn everybody(me: Option<&str>, is_duet: bool, evening: &EveningSingers, mics: &MicsNow) -> Vec<NextSinger> {
    let mut all: Vec<Who> = evening.all().iter().map(|singer| Who::Name(singer.name.clone())).collect();
    let me = me.map(|name| Who::Name(name.to_owned()));
    all.sort_by_key(|who| {
        let holds = mics.now.iter().any(|mic| mic.usable && mic.holder.as_ref().is_some_and(|holder| holder.is(who)));
        (!me.as_ref().is_some_and(|me| me.is(who)), !holds)
    });
    if all.is_empty() {
        all = mics.now.iter().filter(|mic| mic.usable).map(|mic| Who::Voice(mic.mic)).collect();
    }
    let voiced = |(index, who)| NextSinger { who, voice: is_duet.then_some(index % 2) };
    all.into_iter().take(most_singers(mics.now.len())).enumerate().map(voiced).collect()
}

/// A song for the queue, as a phone asks for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueAdd {
    pub song_id: String,
    /// In the order they were chosen. A name of tonight's singers, or a microphone's unnamed voice; in a duet each with
    /// its voice, 0 or 1. Empty asks for the last sung lineup.
    pub singers: Vec<NextSinger>,
    /// Sing it next; otherwise at the end.
    pub next: bool,
    /// The phone that added it.
    pub client_id: String,
}

/// Why a song was not added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueueRefused {
    /// Not in the library, or not offered now.
    UnknownSong,
    /// Not one of tonight's singers (any more).
    UnknownSinger(String),
    /// A microphone that is not set up.
    UnknownMic(i32),
    /// Nobody, more than [`most_singers`], somebody twice, or voices that do not fit the song.
    Singers,
    /// The app does not take songs from the sofa page yet.
    Later,
}

/// A code the page words in the phone's language ("unknown_singer|Ania").
impl fmt::Display for QueueRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownSong => f.write_str("gone"),
            Self::UnknownSinger(name) => write!(f, "unknown_singer|{name}"),
            Self::UnknownMic(mic) => write!(f, "unknown_mic|{mic}"),
            Self::Singers => f.write_str("singers"),
            Self::Later => f.write_str("later"),
        }
    }
}

impl QueueAdd {
    /// The singers as they go into the queue: names as tonight's list spells them. `is_duet`: the song has two voices.
    pub fn checked(
        &self,
        is_duet: bool,
        evening: &EveningSingers,
        mics: &[PlayerConfig],
    ) -> Result<Vec<NextSinger>, QueueRefused> {
        let defaults;
        let singers = if self.singers.is_empty() {
            defaults = evening.default_singers(if is_duet { 2 } else { 1 });
            &defaults
        } else {
            &self.singers
        };
        checked(singers, is_duet, evening, mics)
    }
}

/// Of a song that is queued already, or still being made: nobody is not an answer. Otherwise as [`QueueAdd::checked`].
pub fn checked(
    singers: &[NextSinger],
    is_duet: bool,
    evening: &EveningSingers,
    mics: &[PlayerConfig],
) -> Result<Vec<NextSinger>, QueueRefused> {
    let count_fits = (1..=most_singers(mics.len())).contains(&singers.len());
    let voices_fit = singers.iter().all(|s| if is_duet { matches!(s.voice, Some(0 | 1)) } else { s.voice.is_none() });
    let twice = singers.iter().enumerate().any(|(i, s)| singers[..i].iter().any(|before| before.who.is(&s.who)));
    if !count_fits || !voices_fit || twice {
        return Err(QueueRefused::Singers);
    }

    singers
        .iter()
        .map(|singer| {
            let who = match &singer.who {
                Who::Name(name) => {
                    let found = evening.find(name).ok_or_else(|| QueueRefused::UnknownSinger(name.clone()))?;
                    Who::Name(found.name.clone())
                }
                Who::Voice(mic) if mics.iter().any(|m| m.id == *mic) => Who::Voice(*mic),
                Who::Voice(mic) => return Err(QueueRefused::UnknownMic(*mic)),
            };
            Ok(NextSinger { who, voice: singer.voice })
        })
        .collect()
}
