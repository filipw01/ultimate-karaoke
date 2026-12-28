//! The microphones as phones see and hand them on (D22, rule 8 of `docs/ui`, step S3): who holds which, the plan for
//! the next song, Pass and Take, naming a voice, and "Is this yours?".

use std::fmt;

use serde::Serialize;
use uk_core::players::{EveningSingers, MicCheck, MicMark, MicNow, NameRefused, PlayerConfig, Who, pass, take};

/// What the app knows about its microphones now.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MicsNow {
    pub voice_names: [Option<String>; 2],
    /// The slots as set up: name, colour, mark.
    pub players: Vec<PlayerConfig>,
    /// Who holds which, which are connected and switched on.
    pub now: Vec<MicNow>,
    /// The plan of the next song while the TV listens; `None` while a song runs or nothing is next.
    pub next: Option<MicCheck>,
    /// The entry `next` is for, as [`OnStageSong::entry_id`](crate::OnStageSong::entry_id).
    pub next_entry_id: String,
    /// While a song runs: the first of the queue, with the microphones as they will be when it is over.
    pub after_this: Option<NextPlan>,
    /// The microphones of the song that runs.
    pub singing: Vec<i32>,
    /// The slots that are phones.
    pub phones: Vec<PhoneSlot>,
}

/// A slot that is a phone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhoneSlot {
    pub mic: i32,
    /// The phone's own id, as it sends it.
    pub phone: String,
    /// Whose phone it is, by name.
    pub of: Option<String>,
}

/// Who would sing a song into which microphone.
#[derive(Debug, Clone, PartialEq)]
pub struct NextPlan {
    /// The queue's entry.
    pub entry_id: String,
    pub check: MicCheck,
    /// Of a duet's two parts.
    pub voice_names: [Option<String>; 2],
}

/// What a phone does with a microphone. Every phone may do each of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MicCommand {
    /// `who` takes `mic`, from whoever has it; a microphone they held before is put down.
    Take { mic: i32, who: Who },
    /// The holder of `mic` hands it to `to`.
    Pass { mic: i32, to: Who },
    /// `mic`, free or held, goes to `name`: a phone does it for somebody else. A new name joins tonight's singers without a
    /// phone; a microphone the person held before is put down.
    Give { mic: i32, name: String },
    /// Whoever holds `mic` without a name is called so; a new name joins tonight's singers without a phone.
    Name { mic: i32, name: String },
    /// "Is this yours?" – "Yes": the TV's swap stays.
    Mine { who: Who },
    /// "No, that is someone else": back to the microphone planned.
    NotMine { who: Who },
}

/// Why a command did nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MicRefused {
    /// Not set up, or not connected and switched on.
    UnknownMic(i32),
    /// Not one of tonight's singers.
    UnknownSinger(String),
    Name(NameRefused),
    /// Somebody with a name holds it: rename them in the singers instead.
    Named,
    /// There is no swap of theirs to answer.
    NoSwap,
    /// The app does not keep microphones for the sofa page yet.
    Later,
}

/// A code the page words in the phone's language ("unknown_mic|3").
impl fmt::Display for MicRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownMic(mic) => write!(f, "unknown_mic|{mic}"),
            Self::UnknownSinger(name) => write!(f, "unknown_singer|{name}"),
            Self::Name(NameRefused::Empty) => f.write_str("empty"),
            Self::Name(NameRefused::Taken) => f.write_str("taken"),
            Self::Name(NameRefused::MicName) => f.write_str("mic_name"),
            Self::Named => f.write_str("named"),
            Self::NoSwap => f.write_str("no_swap"),
            Self::Later => f.write_str("later"),
        }
    }
}

impl MicCommand {
    /// Carries the command out on what the app keeps. `now`: the app's clock for [`MicNow::idle_since`].
    pub fn apply(self, evening: &mut EveningSingers, mics: &mut MicsNow, now: u64) -> Result<(), MicRefused> {
        let known = |who: &Who, evening: &EveningSingers, mics: &MicsNow| match who {
            Who::Name(name) => {
                evening.find(name).map(|s| Who::Name(s.name.clone())).ok_or(MicRefused::UnknownSinger(name.clone()))
            }
            Who::Voice(mic) if mics.now.iter().any(|m| m.mic == *mic && m.usable) => Ok(who.clone()),
            Who::Voice(mic) => Err(MicRefused::UnknownMic(*mic)),
        };
        let usable = |mic: i32, mics: &MicsNow| {
            mics.now.iter().any(|m| m.mic == mic && m.usable).then_some(()).ok_or(MicRefused::UnknownMic(mic))
        };
        // Somebody of tonight by their spelling, or somebody new without a phone.
        let tonight = |name: &str, evening: &mut EveningSingers, mics: &MicsNow| match evening.find(name) {
            Some(singer) => Ok(singer.name.clone()),
            None => evening.add(name, None, &mics.players).map_err(MicRefused::Name),
        };
        match self {
            Self::Take { mic, who } => {
                usable(mic, mics)?;
                let who = known(&who, evening, mics)?;
                mics.now = take(&mics.now, mic, who, now);
            }
            Self::Pass { mic, to } => {
                usable(mic, mics)?;
                let to = known(&to, evening, mics)?;
                mics.now = pass(&mics.now, mic, to, now);
            }
            Self::Give { mic, name } => {
                usable(mic, mics)?;
                let name = tonight(&name, evening, mics)?;
                mics.now = take(&mics.now, mic, Who::Name(name), now);
            }
            Self::Name { mic, name } => {
                usable(mic, mics)?;
                let held = mics.now.iter().find(|m| m.mic == mic).and_then(|m| m.holder.clone());
                if matches!(held, Some(Who::Name(_))) {
                    return Err(MicRefused::Named);
                }
                let name = tonight(&name, evening, mics)?;
                mics.now = take(&mics.now, mic, Who::Name(name.clone()), now);
                if let Some(next) = &mut mics.next {
                    let voice = Who::Voice(mic);
                    for take in next.plan.takes.iter_mut().filter(|take| take.singer.who.is(&voice)) {
                        take.singer.who = Who::Name(name.clone());
                    }
                }
            }
            Self::Mine { who } => {
                let answered = mics.next.as_mut().is_some_and(|next| next.confirm(&who));
                answered.then_some(()).ok_or(MicRefused::NoSwap)?;
            }
            Self::NotMine { who } => {
                let answered = mics.next.as_mut().is_some_and(|next| next.not_theirs(&who));
                answered.then_some(()).ok_or(MicRefused::NoSwap)?;
            }
        }
        Ok(())
    }
}

/// A microphone as every phone sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhoneMic {
    /// The slot, 1–8.
    pub mic: i32,
    /// The name it was given; `None`: the page calls it "Microphone 1" … in the phone's language.
    pub name: Option<String>,
    pub color: String,
    pub mark: MicMark,
    /// Connected and switched on.
    pub usable: bool,
    /// Who holds it, by name.
    pub holder: Option<String>,
    /// Somebody without a name holds it: they sing as the microphone.
    pub unnamed_voice: bool,
    /// It is in the song that runs.
    pub singing: bool,
    /// It is a phone, and `of` whom; `mine`: the one that asks.
    pub phone: bool,
    pub mine: bool,
    pub of: Option<String>,
}

/// One singer's microphone for the next song.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhoneTake {
    /// `None`: a microphone's unnamed voice, `voice_of`.
    pub name: Option<String>,
    pub voice_of: Option<i32>,
    pub voice: Option<usize>,
    pub voice_name: Option<String>,
    /// The microphone to sing into; `None`: there is none left.
    pub mic: Option<i32>,
    /// Who hands it over.
    pub from: Option<String>,
    pub keeps: bool,
    pub heard: bool,
}

/// The next song's plan, as the TV shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhonePlan {
    /// The entry it is for: a song on the stage also after it is over, until the next one is there.
    pub entry_id: String,
    pub takes: Vec<PhoneTake>,
    pub may_start: bool,
}

/// "Is this yours?" on the phone of the singer whose microphone the TV swapped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AskMine {
    pub planned: i32,
    pub now: i32,
}

impl MicsNow {
    /// `client`: the phone that asks.
    pub fn phone_mics(&self, client: Option<&str>) -> Vec<PhoneMic> {
        self.players
            .iter()
            .map(|player| {
                let now = self.now.iter().find(|m| m.mic == player.id);
                let holder = now.and_then(|m| m.holder.as_ref());
                let phone = self.phones.iter().find(|phone| phone.mic == player.id);
                PhoneMic {
                    mic: player.id,
                    name: player.mic_name.clone().filter(|_| phone.is_none()),
                    color: player.mic_color().key().to_owned(),
                    mark: player.mark,
                    usable: now.is_some_and(|m| m.usable),
                    holder: match holder {
                        Some(Who::Name(name)) => Some(name.clone()),
                        _ => None,
                    },
                    unnamed_voice: matches!(holder, Some(Who::Voice(_))),
                    singing: self.singing.contains(&player.id),
                    phone: phone.is_some(),
                    mine: phone.is_some_and(|phone| Some(phone.phone.as_str()) == client),
                    of: phone.and_then(|phone| phone.of.clone()),
                }
            })
            .collect()
    }

    pub fn phone_plan(&self) -> Option<PhonePlan> {
        self.next.as_ref().map(|next| PhonePlan::of(next, &self.next_entry_id, &self.voice_names))
    }

    /// Of the song after the one that runs.
    pub fn phone_plan_after(&self) -> Option<PhonePlan> {
        self.after_this
            .as_ref()
            .map(|after| PhonePlan { may_start: false, ..PhonePlan::of(&after.check, &after.entry_id, &after.voice_names) })
    }

    /// The question for the phone of `singer`, if the TV swapped their microphone and they have not answered.
    pub fn ask_mine(&self, singer: &str) -> Option<AskMine> {
        let who = Who::Name(singer.to_owned());
        let swap = self.next.as_ref()?.swaps().find(|swap| swap.who.is(&who))?;
        Some(AskMine { planned: swap.planned, now: swap.now })
    }
}

impl PhonePlan {
    fn of(check: &MicCheck, entry_id: &str, voice_names: &[Option<String>; 2]) -> Self {
        let name = |who: &Who| match who {
            Who::Name(name) => Some(name.clone()),
            Who::Voice(_) => None,
        };
        let takes = check.plan.as_shown().into_iter().map(|take| PhoneTake {
            name: name(&take.singer.who),
            voice: take.singer.voice,
            voice_name: take.singer.voice.and_then(|i| voice_names.get(i)?.clone()),
            voice_of: match take.singer.who {
                Who::Voice(mic) => Some(mic),
                Who::Name(_) => None,
            },
            mic: take.mic,
            from: take.from.as_ref().and_then(name),
            keeps: take.keeps,
            heard: take.heard,
        });
        Self { entry_id: entry_id.to_owned(), takes: takes.collect(), may_start: check.may_start() }
    }
}
