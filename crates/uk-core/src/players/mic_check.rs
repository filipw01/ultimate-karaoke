//! What was heard before a song, over its [`MicPlan`]: a voice in a singer's microphone makes them ready, and a voice in
//! the one microphone nobody expected while one planned microphone is still silent swaps the two. After the start nothing
//! swaps by itself: [`pass`] and [`take`] are what phones ask for.

use serde::{Deserialize, Serialize};

use super::{MicNow, MicPlan, MicTake, Who};

/// The plan changed because the singer picked up another microphone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Swap {
    pub who: Who,
    /// The one planned for them.
    pub planned: i32,
    /// The one they sing into.
    pub now: i32,
}

/// What a voice in a microphone changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Heard {
    /// Nothing: heard before, or a voice nobody planned that is not clearly anybody's.
    Nothing,
    /// This singer is ready.
    Ready(Who),
    /// This singer is ready in another microphone than planned.
    Swapped(Swap),
}

/// The plan of the next song while the TV listens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MicCheck {
    pub plan: MicPlan,
    /// The microphones that heard a voice since the plan was made, in that order.
    pub heard: Vec<i32>,
    /// Takes as planned before a swap that the singer has not confirmed yet: their phone asks "Is this yours?".
    #[serde(default)]
    pub unconfirmed: Vec<MicTake>,
    /// Microphones a singer said are not theirs: their voice swaps nothing any more.
    #[serde(default)]
    pub not_theirs: Vec<i32>,
}

impl MicCheck {
    pub fn new(plan: MicPlan) -> Self {
        Self { plan, heard: Vec::new(), unconfirmed: Vec::new(), not_theirs: Vec::new() }
    }

    /// The swaps their singers have not answered yet: (as planned, as now).
    pub fn swaps(&self) -> impl Iterator<Item = Swap> + '_ {
        self.unconfirmed.iter().filter_map(|before| {
            let now = self.plan.takes.iter().find(|take| take.singer.who.is(&before.singer.who))?;
            Some(Swap { who: now.singer.who.clone(), planned: before.mic?, now: now.mic? })
        })
    }

    /// "Yes, this is mine": the swap stays. `false`: there was none to answer.
    pub fn confirm(&mut self, who: &Who) -> bool {
        let before = self.unconfirmed.len();
        self.unconfirmed.retain(|take| !take.singer.who.is(who));
        self.unconfirmed.len() != before
    }

    /// "No, that is someone else": the singer goes back to the microphone planned for them, still to be heard, and the
    /// voice in the other one swaps nothing any more. `false`: there was no swap to take back.
    pub fn not_theirs(&mut self, who: &Who) -> bool {
        let Some(at) = self.unconfirmed.iter().position(|take| take.singer.who.is(who)) else { return false };
        let before = self.unconfirmed.remove(at);
        let Some(take) = self.plan.takes.iter_mut().find(|take| take.singer.who.is(who)) else { return false };
        self.not_theirs.extend(take.mic);
        *take = before;
        true
    }

    /// Every singer with a microphone was heard: the song may start.
    pub fn may_start(&self) -> bool {
        self.plan.all_heard()
    }

    /// A voice in microphone `mic` (a slot), before the start.
    pub fn voice_in(&mut self, mic: i32) -> Heard {
        if !self.heard.contains(&mic) {
            self.heard.push(mic);
        }

        if let Some(take) = self.plan.takes.iter_mut().find(|take| take.mic == Some(mic)) {
            if std::mem::replace(&mut take.heard, true) {
                return Heard::Nothing;
            }
            return Heard::Ready(take.singer.who.clone());
        }

        let planned = |mic: &i32| self.plan.takes.iter().any(|take| take.mic == Some(*mic));
        let ignored = |mic: &i32| self.not_theirs.contains(mic);
        let unexpected: Vec<i32> = self.heard.iter().copied().filter(|mic| !planned(mic) && !ignored(mic)).collect();
        let mut silent = self.plan.takes.iter_mut().filter(|take| take.mic.is_some() && !take.heard);
        let (Some(take), None, [only]) = (silent.next(), silent.next(), unexpected.as_slice()) else {
            return Heard::Nothing;
        };

        let swap = Swap { who: take.singer.who.clone(), planned: take.mic.unwrap_or_default(), now: *only };
        let before = take.clone();
        (take.mic, take.heard, take.keeps, take.from) = (Some(*only), true, false, None);
        self.unconfirmed.push(before);
        Heard::Swapped(swap)
    }
}

/// During a song or between songs: the holder of `mic` hands it to `to`, who leaves the one they had on the table.
pub fn pass(mics: &[MicNow], mic: i32, to: Who, now: u64) -> Vec<MicNow> {
    take(mics, mic, to, now)
}

/// `who` takes `mic`, from whoever has it; a microphone they held before is put down.
pub fn take(mics: &[MicNow], mic: i32, who: Who, now: u64) -> Vec<MicNow> {
    mics.iter()
        .map(|it| match &it.holder {
            _ if it.mic == mic => MicNow { holder: Some(who.clone()), ..it.clone() },
            Some(holder) if holder.is(&who) => MicNow { holder: None, idle_since: now, ..it.clone() },
            _ => it.clone(),
        })
        .collect()
}
