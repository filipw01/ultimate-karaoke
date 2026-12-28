//! "A voice was heard in microphone N": before each song the TV says who takes which microphone, and being heard in it
//! is the confirmation (the sofa interface, rule 8). Fed with the engine's analysis, 30 times a second, on the analysis
//! thread or the caller's; the audio callback does nothing more for it.
//!
//! The times come from recordings (`voice_tests::recorded_material_numbers`, material from `tests/voice_material.py`):
//! with YIN's clarity at 0.8 or more, speech into a held microphone is voiced for 495–990 ms of its best 1.5 s, and so is
//! singing. A cough is voiced for 132 ms (its last, buzzing phase), a microphone knocked twice 198 ms (it rings at 90 Hz),
//! a lone "Hej!" 165 ms, a quiet room never. 400 ms in 1.5 s lies between them with a margin of two either way: steady
//! speech is heard after about a second, a cough or a bump is not.
//!
//! A microphone lying on the table a metre away hears the same speech about 20–26 dB lower and voiced almost as often, so
//! voicing cannot tell it from the held one; the level can. Each tick compares a microphone's level with the loudest other
//! one at the same moment, with the input gains taken out, and [`VoiceEvent::Heard`] carries the median of that lead.
//!
//! A household with one microphone has nothing to compare with, and between songs the TV plays: music has a pitch too, so a
//! microphone beside it is heard. [`VoiceEvent::Heard`] therefore also says how much louder the microphone is than its
//! own floor, the median level of the three seconds before the voice. A microphone that is heard already is heard again
//! when its voice becomes [`LOUDER_AGAIN_DB`] louder: somebody picked up the microphone that was hearing the TV. That
//! works while the TV reaches the microphone well below the voice (20 dB measured); a microphone lying beside a loud
//! speaker, 10 dB below the voice, cannot tell somebody picking it up from the music.
//!
//! With more than four microphones open ([`CROWD`]) singers try theirs at the same time, or one right after the other, and
//! waiting for a moment in which one is alone takes too long (`voice_tests`, eight microphones that hear each other). There a
//! microphone is held as well when nobody is clearly louder, it is clearly louder than its own floor, and it has a pitch of
//! its own: the TV and a talker beside the table give the same pitch to every microphone they reach. And one that was heard
//! only from the neighbour is told again once it is held.
//! Whoever sings already when the microphones are opened, or when the room's music changes, has no floor but their own voice:
//! for them it is enough that the pitch is clearly their own ([`OwnPitch::Clear`]).

use std::collections::VecDeque;

use super::PitchSample;

/// Voiced at this clarity or more. The scorer asks for 0.9, which counts only 18–23 % of speech as voiced.
pub const VOICED_CLARITY: f64 = 0.8;
/// Ticks of 33 ms looked back on: 1.5 s.
pub const WINDOW_TICKS: usize = 45;
/// Voiced ticks within the window to be heard: 400 ms.
pub const HEARD_TICKS: usize = 12;
/// Ticks before the window whose median level is the floor: 3 s.
pub const FLOOR_TICKS: usize = 90;
/// Fewer ticks than this before the window, and there is no floor yet.
const LEAST_FLOOR_TICKS: usize = 30;
/// How much louder than every other microphone the one heard should be to be the one held. A held microphone measured
/// 22–25 dB above one lying a metre away; two on a table near the TV differ by a few dB.
pub const CLEARLY_LOUDER_DB: f64 = 10.0;
/// How much louder than its own floor a microphone should be to be held, when no other one is open. Measured with one
/// microphone lying beside the TV: the TV alone rose by 9.2 dB at most (a song starting out of a quiet room); a voice
/// that picked it up rose by 21.4 dB over a TV 20 dB below the voice, but only by 9.7 dB over one 10 dB below it.
pub const CLEARLY_RISEN_DB: f64 = 12.0;
/// A microphone heard already is heard again when its voice is this much louder than when it was heard. At 6 or 3 dB
/// the start of a song after a quiet room was heard again with a rise of 10.4–10.9 dB; a voice over a loud TV never
/// rose more than 9.7 dB at any step.
pub const LOUDER_AGAIN_DB: f64 = 10.0;
/// More open microphones than this are a crowd.
const CROWD: usize = 4;
/// Ticks of the window with a pitch of its own that need no floor. Eight microphones that hear the TV's songs, up to 9 dB and
/// 100 ms apart, had 9 at the most; eight steady singers 25 to 44.
const CLEAR_TICKS: usize = 18;
/// Two microphones closer than this, half a semitone, hear the same voice.
const SAME_PITCH: f64 = 1.03;
/// A level of nothing at all.
const FLOOR_DB: f64 = -120.0;

/// In a crowd: at how many of its voiced moments no other microphone that is about as loud had the same pitch.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OwnPitch {
    /// Not at most of them, or there is no crowd.
    #[default]
    No,
    /// At most of them.
    Mostly,
    /// At most of them, and for [`CLEAR_TICKS`] of the window.
    Clear,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VoiceEvent {
    /// A voice in this microphone: voiced for [`HEARD_TICKS`] of the last [`WINDOW_TICKS`]. Told once, and again if it
    /// becomes [`LOUDER_AGAIN_DB`] louder, until it is quiet again.
    Heard {
        player_id: i32,
        /// Median level of its voiced moments, dBFS after the input gain.
        level_db: f64,
        /// Median of how much louder it was than the loudest other microphone at the same moments, the input gains taken
        /// out. `None`: no other microphone is open.
        lead_db: Option<f64>,
        /// How much louder it is than its own floor (the median level of the [`FLOOR_TICKS`] before the window). `None`:
        /// it was not open long enough before.
        rise_db: Option<f64>,
        own_pitch: OwnPitch,
    },
    /// Nothing voiced for [`WINDOW_TICKS`].
    Quiet { player_id: i32 },
}

impl VoiceEvent {
    pub fn player_id(&self) -> i32 {
        match self {
            Self::Heard { player_id, .. } | Self::Quiet { player_id } => *player_id,
        }
    }

    /// Held and talked into, not lying on the table and hearing the room or the TV: [`CLEARLY_LOUDER_DB`] louder than every
    /// other microphone; with no other one open, [`CLEARLY_RISEN_DB`] louder than its own floor. In a crowd also with a pitch
    /// of its own, while no other one is clearly louder: louder than its own floor, or clearly its own.
    pub fn is_held(&self) -> bool {
        match *self {
            Self::Heard { lead_db: Some(lead), .. } if lead >= CLEARLY_LOUDER_DB => true,
            Self::Heard { lead_db, rise_db, own_pitch, .. } => {
                let has_risen = rise_db.is_some_and(|rise| rise >= CLEARLY_RISEN_DB);
                match (lead_db, own_pitch) {
                    (None, _) => has_risen,
                    (Some(_), OwnPitch::No) => false,
                    (Some(lead), own) => lead >= -CLEARLY_LOUDER_DB && (has_risen || own == OwnPitch::Clear),
                }
            }
            Self::Quiet { .. } => false,
        }
    }

    /// Heard and [`CLEARLY_LOUDER_DB`] louder than every other microphone, or the only one open. Prefer
    /// [`is_held`](Self::is_held), which also judges the only one open.
    pub fn is_clearly_loudest(&self) -> bool {
        matches!(self, Self::Heard { lead_db, .. } if lead_db.is_none_or(|lead| lead >= CLEARLY_LOUDER_DB))
    }
}

/// Every open microphone's voice, from the analysis the engine sends ([`MicEvent::Analyzed`](super::MicEvent)).
#[derive(Debug, Default)]
pub struct Voices {
    mics: Vec<Mic>,
}

#[derive(Debug)]
struct Mic {
    player_id: i32,
    /// The floor's ticks and then the window's, oldest first.
    ticks: VecDeque<Tick>,
    /// Voiced ticks in the window.
    voiced: usize,
    /// The level it was last heard at.
    heard_at_db: Option<f64>,
    /// Told as held since it was quiet.
    told_held: bool,
}

#[derive(Debug, Clone, Copy)]
struct Tick {
    voiced: bool,
    level_db: f64,
    lead_db: Option<f64>,
    own_pitch: bool,
}

impl Voices {
    pub fn new() -> Self {
        Self::default()
    }

    /// One tick of every microphone, as the engine analysed them at the same moment. A microphone missing from a tick is
    /// forgotten.
    pub fn push(&mut self, samples: &[PitchSample]) -> Vec<VoiceEvent> {
        self.mics.retain(|m| samples.iter().any(|s| s.player_id == m.player_id));
        let db = |rms: f64| if rms > 0.0 { (20.0 * rms.log10()).max(FLOOR_DB) } else { FLOOR_DB };
        // What reached the microphone: the gain the user set taken out.
        let before_gain = |s: &PitchSample| db(s.level_rms / s.input_gain.max(1e-6));
        let is_crowd = samples.len() > CROWD;
        // As loud, or louder, with the same pitch: both hear one voice, or the TV.
        let is_same = |s: &PitchSample, o: &PitchSample| {
            o.player_id != s.player_id
                && before_gain(o) > before_gain(s) - CLEARLY_LOUDER_DB
                && o.frequency_hz > 0.0
                && (s.frequency_hz / o.frequency_hz).max(o.frequency_hz / s.frequency_hz) < SAME_PITCH
        };
        let mut events = vec![];
        for sample in samples {
            let loudest_other = samples.iter().filter(|o| o.player_id != sample.player_id).map(before_gain).reduce(f64::max);
            let tick = Tick {
                voiced: sample.frequency_hz > 0.0 && sample.clarity >= VOICED_CLARITY,
                level_db: db(sample.level_rms),
                lead_db: loudest_other.map(|other| before_gain(sample) - other),
                own_pitch: is_crowd && sample.frequency_hz > 0.0 && !samples.iter().any(|other| is_same(sample, other)),
            };
            let at = match self.mics.iter().position(|m| m.player_id == sample.player_id) {
                Some(at) => at,
                None => {
                    self.mics.push(Mic::new(sample.player_id));
                    self.mics.len() - 1
                }
            };
            events.extend(self.mics[at].push(tick, is_crowd));
        }
        events
    }

    /// Heard now.
    pub fn is_heard(&self, player_id: i32) -> bool {
        self.mics.iter().any(|m| m.player_id == player_id && m.heard_at_db.is_some())
    }

    /// Forgets everything: for the next song's plan.
    pub fn reset(&mut self) {
        self.mics.clear();
    }
}

impl Mic {
    fn new(player_id: i32) -> Self {
        Self {
            player_id,
            ticks: VecDeque::with_capacity(FLOOR_TICKS + WINDOW_TICKS + 1),
            voiced: 0,
            heard_at_db: None,
            told_held: false,
        }
    }

    fn push(&mut self, tick: Tick, is_crowd: bool) -> Option<VoiceEvent> {
        self.voiced += usize::from(tick.voiced);
        self.ticks.push_back(tick);
        if self.ticks.len() > WINDOW_TICKS {
            // It leaves the window for the floor.
            self.voiced -= usize::from(self.ticks[self.ticks.len() - WINDOW_TICKS - 1].voiced);
        }
        if self.ticks.len() > FLOOR_TICKS + WINDOW_TICKS {
            self.ticks.pop_front();
        }
        let floor_ticks = self.ticks.len().saturating_sub(WINDOW_TICKS);
        let window = || self.ticks.iter().skip(floor_ticks);
        if self.voiced >= HEARD_TICKS {
            let level_db = median(window().filter(|t| t.voiced).map(|t| t.level_db));
            let is_known = self.heard_at_db.is_some_and(|before| level_db < before + LOUDER_AGAIN_DB);
            if is_known && (self.told_held || !is_crowd) {
                return None;
            }
            let leads: Vec<f64> = window().filter(|t| t.voiced).filter_map(|t| t.lead_db).collect();
            let lead_db = (!leads.is_empty()).then(|| median(leads.into_iter()));
            let floor =
                (floor_ticks >= LEAST_FLOOR_TICKS).then(|| median(self.ticks.iter().take(floor_ticks).map(|t| t.level_db)));
            let rise_db = floor.map(|floor| level_db - floor);
            let own = window().filter(|t| t.voiced && t.own_pitch).count();
            let own_pitch = match own {
                own if 2 * own <= self.voiced => OwnPitch::No,
                CLEAR_TICKS.. => OwnPitch::Clear,
                _ => OwnPitch::Mostly,
            };
            let heard = VoiceEvent::Heard { player_id: self.player_id, level_db, lead_db, rise_db, own_pitch };
            if is_known && !heard.is_held() {
                return None;
            }
            self.heard_at_db = Some(level_db);
            self.told_held = heard.is_held();
            return Some(heard);
        }
        if self.voiced == 0 && self.heard_at_db.take().is_some() {
            self.told_held = false;
            return Some(VoiceEvent::Quiet { player_id: self.player_id });
        }
        None
    }
}

fn median(values: impl Iterator<Item = f64>) -> f64 {
    let mut values: Vec<f64> = values.collect();
    values.sort_by(f64::total_cmp);
    match values.len() {
        0 => f64::NAN,
        n if n % 2 == 1 => values[n / 2],
        n => 0.5 * (values[n / 2 - 1] + values[n / 2]),
    }
}
