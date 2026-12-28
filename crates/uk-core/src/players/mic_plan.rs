//! Who takes which microphone before a song (D22, rule 8 of `docs/ui`): the one they hold; else the one that has been
//! free the longest; else one held by somebody who does not sing next, the one who sang longest ago first.

use serde::{Deserialize, Serialize};

use super::PlayerConfig;
use crate::casing::eq_ignore_case;

/// A singer: a name of the evening, or the unnamed voice of a microphone ("Red, taped"), which sings as it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Who {
    Name(String),
    /// Whoever holds this slot's microphone and gave no name.
    Voice(i32),
}

impl Who {
    /// Names without regard to case.
    pub fn is(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Name(a), Self::Name(b)) => eq_ignore_case(a, b),
            (Self::Voice(a), Self::Voice(b)) => a == b,
            _ => false,
        }
    }
}

/// One of the next song's singers, in the queue's order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NextSinger {
    pub who: Who,
    /// The duet voice, 0 or 1; `None`: not a duet.
    pub voice: Option<usize>,
}

/// A microphone as it is now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MicNow {
    /// The slot, 1–8.
    pub mic: i32,
    /// Connected and switched on.
    pub usable: bool,
    /// Who has it in their hand; `None`: on the table.
    pub holder: Option<Who>,
    /// When it was put down, or when its holder last sang: any number that grows with time (a song's number, a second).
    /// Smaller is longer ago.
    pub idle_since: u64,
    /// A phone is in the hand of whoever holds it: nobody else is told to take it, from them or from the table.
    #[serde(default)]
    pub phone: bool,
}

/// What one singer does before the song.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MicTake {
    pub singer: NextSinger,
    /// The microphone to sing into; `None`: there is none left ("no microphone for X").
    pub mic: Option<i32>,
    /// Who hands it over; `None`: they hold it already, or it lies free.
    pub from: Option<Who>,
    /// They hold it already.
    pub keeps: bool,
    /// A voice was heard in it since the plan was made ([`MicCheck`](super::MicCheck)).
    pub heard: bool,
}

/// The next song's plan, one entry per singer in their order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MicPlan {
    pub takes: Vec<MicTake>,
}

impl MicPlan {
    /// The singers left without a microphone.
    pub fn without_mic(&self) -> impl Iterator<Item = &NextSinger> {
        self.takes.iter().filter(|take| take.mic.is_none()).map(|take| &take.singer)
    }

    /// Every singer with a microphone was heard in it. A singer without one does not hold the song up: it starts with
    /// Start (or Enter) only if nobody has a microphone.
    pub fn all_heard(&self) -> bool {
        let with_mic = || self.takes.iter().filter(|take| take.mic.is_some());
        with_mic().next().is_some() && with_mic().all(|take| take.heard)
    }

    /// In the order of the singers. More than four stand on the screen by the numbers of their microphones, and so they are
    /// here; whoever has none comes last.
    pub fn as_shown(&self) -> Vec<&MicTake> {
        let mut takes: Vec<&MicTake> = self.takes.iter().collect();
        if takes.len() > PlayerConfig::ALWAYS_THERE as usize {
            takes.sort_by_key(|take| take.mic.unwrap_or(i32::MAX));
        }
        takes
    }

    /// The microphone this singer is to take.
    pub fn mic_of(&self, who: &Who) -> Option<i32> {
        self.takes.iter().find(|take| take.singer.who.is(who)).and_then(|take| take.mic)
    }

    /// Who holds what once the plan is carried out: the planned singers hold theirs, the others keep what was not taken
    /// from them.
    pub fn holders_after(&self, mics: &[MicNow]) -> Vec<MicNow> {
        mics.iter()
            .map(|now| {
                let take = self.takes.iter().find(|take| take.mic == Some(now.mic));
                let holder = take.map_or_else(|| now.holder.clone(), |take| Some(take.singer.who.clone()));
                MicNow { holder, ..now.clone() }
            })
            .collect()
    }
}

/// The plan for the next song.
pub fn plan_mics(singers: &[NextSinger], mics: &[MicNow]) -> MicPlan {
    let usable: Vec<&MicNow> = mics.iter().filter(|mic| mic.usable).collect();
    let sings_next = |who: &Who| singers.iter().any(|singer| singer.who.is(who));
    let mut given: Vec<Option<(i32, Option<Who>, bool)>> = vec![None; singers.len()];
    let mut taken: Vec<i32> = Vec::new();

    // The one they hold. An unnamed voice is its microphone.
    for (i, singer) in singers.iter().enumerate() {
        let held = match &singer.who {
            Who::Voice(slot) => usable.iter().find(|mic| mic.mic == *slot),
            who => usable.iter().find(|mic| mic.holder.as_ref().is_some_and(|holder| holder.is(who))),
        };
        if let Some(mic) = held.filter(|mic| !taken.contains(&mic.mic)) {
            let keeps = mic.holder.as_ref().is_none_or(|holder| holder.is(&singer.who));
            let from = mic.holder.clone().filter(|_| !keeps);
            given[i] = Some((mic.mic, from, keeps));
            taken.push(mic.mic);
        }
    }

    let by_idle = |list: &mut Vec<&MicNow>| list.sort_by_key(|mic| (mic.idle_since, mic.mic));
    let on_the_table = usable.iter().copied().filter(|mic| !mic.phone);
    let mut free: Vec<&MicNow> = on_the_table.clone().filter(|mic| mic.holder.is_none()).collect();
    by_idle(&mut free);
    let mut spare: Vec<&MicNow> =
        on_the_table.filter(|mic| mic.holder.as_ref().is_some_and(|holder| !sings_next(holder))).collect();
    by_idle(&mut spare);
    for (i, singer) in singers.iter().enumerate() {
        if given[i].is_some() || matches!(singer.who, Who::Voice(_)) {
            continue;
        }

        let mut next = free.iter().chain(&spare).filter(|mic| !taken.contains(&mic.mic));
        if let Some(mic) = next.next() {
            given[i] = Some((mic.mic, mic.holder.clone(), false));
            taken.push(mic.mic);
        }
    }

    let takes = singers.iter().zip(given).map(|(singer, given)| {
        let (mic, from, keeps) = given.map_or((None, None, false), |(mic, from, keeps)| (Some(mic), from, keeps));
        MicTake { singer: singer.clone(), mic, from, keeps, heard: false }
    });
    MicPlan { takes: takes.collect() }
}
