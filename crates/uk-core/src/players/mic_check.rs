//! What was heard before a song, over its [`MicPlan`]: a voice in a singer's microphone makes them ready, and a voice in
//! the one microphone nobody expected while one planned microphone is still silent swaps the two. After the start nothing
//! swaps by itself: [`pass`] and [`take`] are what phones ask for.

use serde::{Deserialize, Serialize};

use super::{MicNow, MicPlan, Who};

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
}

impl MicCheck {
    pub fn new(plan: MicPlan) -> Self {
        Self { plan, heard: Vec::new() }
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
        let unexpected: Vec<i32> = self.heard.iter().copied().filter(|mic| !planned(mic)).collect();
        let mut silent = self.plan.takes.iter_mut().filter(|take| take.mic.is_some() && !take.heard);
        let (Some(take), None, [only]) = (silent.next(), silent.next(), unexpected.as_slice()) else {
            return Heard::Nothing;
        };

        let swap = Swap { who: take.singer.who.clone(), planned: take.mic.unwrap_or_default(), now: *only };
        (take.mic, take.heard, take.keeps, take.from) = (Some(*only), true, false, None);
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
