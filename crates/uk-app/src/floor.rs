//! Who holds which microphone between songs, and the next song's plan (D22): who takes which microphone, and whose voice
//! was heard in it. The TV shows it; the song may start once every singer with a microphone was heard, and always with
//! Start on a phone or Enter. Pure: the desk tells it the voices ([`Floor::hear`]) and which microphones are usable, the
//! party which song comes next.
//!
//! A song queued with no singers named is for whoever holds a microphone: the singers of the song before, then every
//! microphone held since it ended, each under its holder's name, else as the microphone. Nobody known at all: every
//! usable microphone gets a lane. In a duet the voices alternate in that order, unless a phone set them.

use serde::{Deserialize, Serialize};
use uk_audio::mics::VoiceEvent;
use uk_core::players::{Heard, MicCheck, MicNow, MicPlan, NextSinger, PlayerConfig, Who, plan_mics};

#[derive(Debug, Clone)]
pub struct Floor {
    mics: Vec<MicNow>,
    /// Whose voice is in which microphone now (heard, not yet quiet).
    speaking: Vec<i32>,
    /// Who sang the song before, in their order.
    sang: Vec<Who>,
    /// The microphones held since the song before ended, in that order.
    held: Vec<i32>,
    next: Option<Next>,
    in_song: bool,
    /// What phones said during the song: it counts once the song is over.
    taken_in_song: Vec<(i32, Who)>,
    /// Who left the evening during the song: it counts once the song is over.
    left_in_song: Vec<Who>,
    /// Grows with every song.
    clock: u64,
}

#[derive(Debug, Clone)]
struct Next {
    /// The party's name for it: a new one is a new plan.
    key: u32,
    named: Vec<NextSinger>,
    voices: usize,
    singers: Vec<NextSinger>,
    /// Nobody was known: every usable microphone sings, also one switched on later.
    everyone: bool,
    check: MicCheck,
}

impl Default for Floor {
    fn default() -> Self {
        Self {
            mics: (1..=PlayerConfig::ALWAYS_THERE).map(unused).collect(),
            speaking: Vec::new(),
            sang: Vec::new(),
            held: Vec::new(),
            next: None,
            in_song: false,
            taken_in_song: Vec::new(),
            left_in_song: Vec::new(),
            clock: 0,
        }
    }
}

impl Floor {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mics(&self) -> &[MicNow] {
        &self.mics
    }

    /// The microphones there are, by number. One that is no more is on the stage until its song is over.
    pub fn set_slots(&mut self, slots: &[i32]) {
        let mut mics = self.mics.clone();
        mics.retain(|now| self.in_song || slots.contains(&now.mic));
        mics.extend(slots.iter().filter(|slot| self.mics.iter().all(|now| now.mic != **slot)).map(|&slot| unused(slot)));
        mics.sort_by_key(|now| now.mic);
        if mics != self.mics {
            self.mics = mics;
            self.replan();
        }
    }

    /// Connected and switched on.
    pub fn set_usable(&mut self, usable: &[i32]) {
        if self.mics.iter().all(|now| now.usable == usable.contains(&now.mic)) {
            return;
        }
        for now in &mut self.mics {
            now.usable = usable.contains(&now.mic);
        }
        self.speaking.retain(|mic| usable.contains(mic));
        self.replan();
    }

    /// Which of them are phones.
    pub fn set_phones(&mut self, phones: &[i32]) {
        if self.mics.iter().all(|now| now.phone == phones.contains(&now.mic)) {
            return;
        }
        for now in &mut self.mics {
            now.phone = phones.contains(&now.mic);
        }
        self.replan();
    }

    /// The next song. `named`: as a phone or the host chose them; empty: whoever holds a microphone. `voices`: 2 for a duet.
    /// The same again keeps what was heard.
    pub fn prepare(&mut self, key: u32, named: Vec<NextSinger>, voices: usize) {
        if self.next.as_ref().is_some_and(|next| next.key == key && next.named == named && next.voices == voices) {
            return;
        }
        let singers = self.singers_for(&named, voices);
        let everyone = named.is_empty() && self.sang.is_empty() && self.held.is_empty();
        let check = MicCheck::new(plan_mics(&singers, &self.mics));
        self.next = Some(Next { key, named, voices, singers, everyone, check });
    }

    /// No song is coming.
    pub fn forget_next(&mut self) {
        self.next = None;
    }

    /// A voice in a microphone, or its end. Between songs only. `Some`: it was held, with what it changed in the plan.
    pub fn hear(&mut self, event: &VoiceEvent) -> Option<Heard> {
        if self.in_song {
            return None;
        }
        let mic = event.player_id();
        match event {
            VoiceEvent::Quiet { .. } => {
                self.speaking.retain(|it| *it != mic);
                return None;
            }
            VoiceEvent::Heard { .. } if !self.speaking.contains(&mic) => self.speaking.push(mic),
            VoiceEvent::Heard { .. } => {}
        }
        if !event.is_held() || !self.mics.iter().any(|now| now.mic == mic && now.usable) {
            return None;
        }
        if !self.held.contains(&mic) {
            self.held.push(mic);
        }
        let holder = self.holder_or_voice(mic);
        let next = self.next.as_mut()?;
        let planned = next.check.plan.takes.iter().any(|take| take.mic == Some(mic));
        let known = next.singers.iter().any(|singer| singer.who.is(&holder));
        if next.named.is_empty() && !planned && !known {
            // Whoever holds a microphone: one more lane
            let voice = (next.voices > 1).then_some(next.singers.len() % 2);
            next.singers.push(NextSinger { who: holder, voice });
            self.replan();
        }
        Some(self.next.as_mut()?.check.voice_in(mic))
    }

    pub fn plan(&self) -> Option<&MicPlan> {
        self.next.as_ref().map(|next| &next.check.plan)
    }

    /// The party's name for the song of the [`plan`](Self::plan).
    pub fn next_key(&self) -> Option<u32> {
        self.next.as_ref().map(|next| next.key)
    }

    /// These microphones sing these parts of the next song, a duet. Its singers, their microphones and what was heard stay:
    /// the answer is all of them, as [`prepare`](Self::prepare) takes them for the same plan. Not during a song.
    pub fn set_voices(&mut self, voices: &[(i32, usize)]) -> Option<Vec<NextSinger>> {
        let next = self.next.as_mut().filter(|next| !self.in_song && next.voices > 1)?;
        for take in &mut next.check.plan.takes {
            if let Some((_, voice)) = voices.iter().find(|(mic, _)| take.mic == Some(*mic)) {
                take.singer.voice = Some(*voice);
            }
        }
        next.singers = next.check.plan.takes.iter().map(|take| take.singer.clone()).collect();
        next.named = next.singers.clone();
        next.everyone = false;
        Some(next.singers.clone())
    }

    /// Every singer with a microphone was heard.
    pub fn may_start(&self) -> bool {
        self.next.as_ref().is_some_and(|next| next.check.may_start())
    }

    /// The song starts: who sings into which microphone, under which name (`None`: as the microphone), with which voice.
    pub fn start(&mut self) -> Vec<Lane> {
        self.in_song = true;
        self.speaking.clear();
        let Some(next) = &self.next else { return Vec::new() };
        let lanes = next.check.plan.takes.iter().filter_map(|take| {
            let name = match &take.singer.who {
                Who::Name(name) => Some(name.clone()),
                Who::Voice(_) => None,
            };
            Some(Lane { mic: take.mic?, name, voice: take.singer.voice })
        });
        lanes.collect()
    }

    /// The song is over, or was stopped: its singers hold their microphones.
    pub fn ended(&mut self) {
        self.in_song = false;
        self.clock += 1;
        if let Some(next) = self.next.take() {
            let plan = &next.check.plan;
            self.mics = plan.holders_after(&self.mics);
            for now in &mut self.mics {
                if plan.takes.iter().any(|take| take.mic == Some(now.mic)) {
                    now.idle_since = self.clock;
                }
            }
            self.sang = plan.takes.iter().filter(|take| take.mic.is_some()).map(|take| take.singer.who.clone()).collect();
        }
        for (mic, who) in std::mem::take(&mut self.taken_in_song) {
            self.mics = uk_core::players::take(&self.mics, mic, who, self.clock);
        }
        self.held.clear();
        for who in std::mem::take(&mut self.left_in_song) {
            self.put_down(&who);
        }
    }

    /// A phone says the holder of `mic` gave it to `to`, or that `to` took it.
    pub fn take(&mut self, mic: i32, to: Who) {
        self.left_in_song.retain(|who| !who.is(&to));
        if self.in_song {
            // Phones show the handoff immediately. The scoring plan stays fixed until ended().
            self.mics = uk_core::players::take(&self.mics, mic, to.clone(), self.clock);
            self.taken_in_song.push((mic, to));
            return;
        }
        self.mics = uk_core::players::take(&self.mics, mic, to, self.clock);
        self.replan();
    }

    /// The next song's check while the TV listens; `None` during a song or with nothing next.
    pub fn check(&self) -> Option<&MicCheck> {
        self.next.as_ref().filter(|_| !self.in_song).map(|next| &next.check)
    }

    /// After a phone answered "Is this yours?", or named a voice in it.
    pub fn set_check(&mut self, check: MicCheck) {
        if let Some(next) = self.next.as_mut().filter(|_| !self.in_song) {
            next.singers = check.plan.takes.iter().map(|take| take.singer.clone()).collect();
            next.check = check;
        }
    }

    /// During a song: the plan of the one after it, as the microphones will be then.
    pub fn check_after(&self, named: Vec<NextSinger>, voices: usize) -> Option<MicCheck> {
        self.in_song.then(|| {
            let mut then = self.clone();
            then.ended();
            // No entry has it
            then.prepare(0, named, voices);
            then.next.map(|next| next.check)
        })?
    }

    /// The microphones of the song that runs.
    pub fn singing(&self) -> Vec<i32> {
        let plan = self.plan().filter(|_| self.in_song);
        plan.map(|plan| plan.takes.iter().filter_map(|take| take.mic).collect()).unwrap_or_default()
    }

    /// For [`MicNow::idle_since`].
    pub fn clock(&self) -> u64 {
        self.clock
    }

    /// A singer has another name now: as holder, as one who sang, and in the plan.
    pub fn rename(&mut self, from: &Who, to: &Who) {
        let rename = |who: &mut Who| {
            if who.is(from) {
                *who = to.clone();
            }
        };
        self.mics.iter_mut().filter_map(|now| now.holder.as_mut()).for_each(rename);
        self.sang.iter_mut().for_each(rename);
        self.taken_in_song.iter_mut().for_each(|(_, who)| rename(who));
        if let Some(next) = &mut self.next {
            next.named.iter_mut().chain(&mut next.singers).for_each(|singer| rename(&mut singer.who));
            let check = &mut next.check;
            for take in check.plan.takes.iter_mut().chain(&mut check.unconfirmed) {
                rename(&mut take.singer.who);
                take.from.iter_mut().for_each(rename);
            }
        }
    }

    /// A singer left the evening: the microphone they held is on the table, and they are not expected in the next song. A
    /// song that runs goes on with them.
    pub fn put_down(&mut self, who: &Who) {
        self.sang.retain(|it| !it.is(who));
        self.taken_in_song.retain(|(_, it)| !it.is(who));
        if self.in_song {
            self.left_in_song.push(who.clone());
        } else {
            // Planned anew without them
            self.next.take_if(|next| next.singers.iter().any(|singer| singer.who.is(who)));
        }
        for now in self.mics.iter_mut().filter(|now| now.holder.as_ref().is_some_and(|holder| holder.is(who))) {
            (now.holder, now.idle_since) = (None, self.clock);
        }
    }

    /// The evening is over: nobody holds a microphone, nobody sang, and the first microphone is the first to be given out
    /// again. Not during a song.
    pub fn end_evening(&mut self) {
        for now in &mut self.mics {
            (now.holder, now.idle_since) = (None, 0);
        }
        self.speaking.clear();
        self.sang.clear();
        self.held.clear();
        self.next = None;
    }

    /// What the TV shows.
    pub fn view(&self) -> FloorView {
        let mics = self.mics.iter().map(|now| FloorMic {
            mic: now.mic,
            label: String::new(),
            usable: now.usable,
            holder: now.holder.clone().map(Into::into),
            speaking: self.speaking.contains(&now.mic),
            phone: false,
        });
        let lanes = self.plan().map(|plan| plan.as_shown().into_iter().map(FloorTake::from).collect()).unwrap_or_default();
        FloorView { mics: mics.collect(), lanes, may_start: self.may_start() }
    }

    fn holder_or_voice(&self, mic: i32) -> Who {
        let now = self.mics.iter().find(|now| now.mic == mic);
        now.and_then(|now| now.holder.clone()).unwrap_or(Who::Voice(mic))
    }

    fn singers_for(&self, named: &[NextSinger], voices: usize) -> Vec<NextSinger> {
        let voice = |i: usize, set: Option<usize>| if voices > 1 { set.or(Some(i % 2)) } else { None };
        if !named.is_empty() {
            return named.iter().enumerate().map(|(i, s)| NextSinger { who: s.who.clone(), voice: voice(i, s.voice) }).collect();
        }
        let mut whos: Vec<Who> = Vec::new();
        let held = self.held.iter().map(|mic| self.holder_or_voice(*mic));
        for who in self.sang.iter().cloned().chain(held) {
            if !whos.iter().any(|it| it.is(&who)) {
                whos.push(who);
            }
        }
        if whos.is_empty() {
            whos = self.mics.iter().filter(|now| now.usable).map(|now| Who::Voice(now.mic)).collect();
        }
        whos.into_iter().enumerate().map(|(i, who)| NextSinger { who, voice: voice(i, None) }).collect()
    }

    /// The same singers over the microphones as they are now; what was heard is heard again in its order. Not during a
    /// song: a lane and its points stay with whoever started it.
    fn replan(&mut self) {
        if self.in_song {
            return;
        }
        let everyone = self.next.as_ref().is_some_and(|next| next.everyone);
        let singers = everyone.then(|| self.next.as_ref().map(|next| self.singers_for(&[], next.voices))).flatten();
        let Some(next) = &mut self.next else { return };
        if let Some(singers) = singers {
            next.singers = singers;
        }
        let was = std::mem::replace(&mut next.check, MicCheck::new(plan_mics(&next.singers, &self.mics)));
        // What phones answered stays answered
        next.check.not_theirs = was.not_theirs;
        for mic in was.heard.into_iter().filter(|mic| self.mics.iter().any(|now| now.mic == *mic && now.usable)) {
            next.check.voice_in(mic);
        }
        let open = |take: &uk_core::players::MicTake| was.unconfirmed.iter().any(|it| it.singer.who.is(&take.singer.who));
        next.check.unconfirmed.retain(open);
    }
}

fn unused(mic: i32) -> MicNow {
    MicNow { mic, usable: false, holder: None, idle_since: 0, phone: false }
}

/// One singer of a song that starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lane {
    pub mic: i32,
    /// `None`: an unnamed voice, who sings as the microphone.
    pub name: Option<String>,
    pub voice: Option<usize>,
}

/// A name of the evening, or the unnamed voice of a microphone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum FloorWho {
    Name(String),
    Voice(i32),
}

impl From<Who> for FloorWho {
    fn from(who: Who) -> Self {
        match who {
            Who::Name(name) => Self::Name(name),
            Who::Voice(mic) => Self::Voice(mic),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct FloorMic {
    pub mic: i32,
    /// "Microphone 2", or the name it was given ("Red, taped"). Empty here: the app fills it in from the settings.
    pub label: String,
    /// Connected and switched on.
    pub usable: bool,
    /// `None`: on the table, or nobody known.
    pub holder: Option<FloorWho>,
    /// A voice is in it now.
    pub speaking: bool,
    /// It is a phone. `false` here: the app fills it in.
    pub phone: bool,
}

/// What one singer does before the song: "Ola takes Blue, from Ania".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct FloorTake {
    pub who: FloorWho,
    /// 0 or 1 in a duet.
    pub voice: Option<u32>,
    pub voice_name: Option<String>,
    /// `None`: no microphone left for them.
    pub mic: Option<i32>,
    /// Who hands it over.
    pub from: Option<FloorWho>,
    /// They hold it already.
    pub keeps: bool,
    /// Their voice was heard in it.
    pub heard: bool,
}

impl From<&uk_core::players::MicTake> for FloorTake {
    fn from(take: &uk_core::players::MicTake) -> Self {
        Self {
            who: take.singer.who.clone().into(),
            voice_name: None,
            voice: take.singer.voice.map(|voice| voice as u32),
            mic: take.mic,
            from: take.from.clone().map(Into::into),
            keeps: take.keeps,
            heard: take.heard,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct FloorView {
    /// 1 to 4, and those of 5 to 8 that were added.
    pub mics: Vec<FloorMic>,
    /// The next song's singers, as [`MicPlan::as_shown`] orders them; empty: no song is coming.
    pub lanes: Vec<FloorTake>,
    /// Every singer with a microphone was heard: the song starts by itself.
    pub may_start: bool,
}
