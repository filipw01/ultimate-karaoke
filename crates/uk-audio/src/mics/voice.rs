//! "A voice was heard in microphone N": before each song the TV says who takes which microphone, and being heard in it
//! is the confirmation (the sofa interface, rule 8). Fed with the engine's analysis, 30 times a second, on the analysis
//! thread or the caller's; the audio callback does nothing more for it.
//!
//! The times come from recordings (`voice_tests::recorded_material_numbers`, material from `local/audio/voice/make.py`):
//! with YIN's clarity at 0.8 or more, speech into a held microphone is voiced for 495–990 ms of its best 1.5 s, and so is
//! singing. A cough is voiced for 132 ms (its last, buzzing phase), a microphone knocked twice 198 ms (it rings at 90 Hz),
//! a lone "Hej!" 165 ms, a quiet room never. 400 ms in 1.5 s lies between them with a margin of two either way: steady
//! speech is heard after about a second, a cough or a bump is not.
//!
//! A microphone lying on the table a metre away hears the same speech about 20–26 dB lower and voiced almost as often, so
//! voicing cannot tell it from the held one; the level can. Each tick compares a microphone's level with the loudest other
//! one at the same moment, and [`VoiceEvent::Heard`] carries the median of that lead.

use std::collections::VecDeque;

use super::PitchSample;

/// Voiced at this clarity or more. The scorer asks for 0.9, which counts only 18–23 % of speech as voiced.
pub const VOICED_CLARITY: f64 = 0.8;
/// Ticks of 33 ms looked back on: 1.5 s.
pub const WINDOW_TICKS: usize = 45;
/// Voiced ticks within the window to be heard: 400 ms.
pub const HEARD_TICKS: usize = 12;
/// How much louder than every other microphone the one heard should be to be the one held. A held microphone measured
/// 18–20 dB above one lying a metre away; two on a table near the TV differ by a few dB.
pub const CLEARLY_LOUDER_DB: f64 = 10.0;
/// A level of nothing at all.
const FLOOR_DB: f64 = -120.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VoiceEvent {
    /// A voice in this microphone: voiced for [`HEARD_TICKS`] of the last [`WINDOW_TICKS`]. Told once, until it is quiet
    /// again.
    Heard {
        player_id: i32,
        /// Median level of its voiced moments, dBFS after the input gain.
        level_db: f64,
        /// Median of how much louder it was than the loudest other microphone at the same moments. `None`: no other
        /// microphone is open.
        lead_db: Option<f64>,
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

    /// Heard and [`CLEARLY_LOUDER_DB`] louder than every other microphone, or the only one open: held and talked into,
    /// not lying on the table and hearing the room.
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
    /// The last ticks, oldest first.
    ticks: VecDeque<Tick>,
    voiced: usize,
    is_heard: bool,
}

#[derive(Debug, Clone, Copy)]
struct Tick {
    voiced: bool,
    level_db: f64,
    lead_db: Option<f64>,
}

impl Voices {
    pub fn new() -> Self {
        Self::default()
    }

    /// One tick of every microphone, as the engine analysed them at the same moment. A microphone missing from a tick is
    /// forgotten.
    pub fn push(&mut self, samples: &[PitchSample]) -> Vec<VoiceEvent> {
        self.mics.retain(|m| samples.iter().any(|s| s.player_id == m.player_id));
        let level_db = |s: &PitchSample| if s.level_rms > 0.0 { (20.0 * s.level_rms.log10()).max(FLOOR_DB) } else { FLOOR_DB };
        let mut events = vec![];
        for sample in samples {
            let loudest_other = samples.iter().filter(|o| o.player_id != sample.player_id).map(level_db).reduce(f64::max);
            let own = level_db(sample);
            let tick = Tick {
                voiced: sample.frequency_hz > 0.0 && sample.clarity >= VOICED_CLARITY,
                level_db: own,
                lead_db: loudest_other.map(|other| own - other),
            };
            let at = match self.mics.iter().position(|m| m.player_id == sample.player_id) {
                Some(at) => at,
                None => {
                    self.mics.push(Mic::new(sample.player_id));
                    self.mics.len() - 1
                }
            };
            events.extend(self.mics[at].push(tick));
        }
        events
    }

    /// Heard now.
    pub fn is_heard(&self, player_id: i32) -> bool {
        self.mics.iter().any(|m| m.player_id == player_id && m.is_heard)
    }

    /// Forgets everything: for the next song's plan.
    pub fn reset(&mut self) {
        self.mics.clear();
    }
}

impl Mic {
    fn new(player_id: i32) -> Self {
        Self { player_id, ticks: VecDeque::with_capacity(WINDOW_TICKS + 1), voiced: 0, is_heard: false }
    }

    fn push(&mut self, tick: Tick) -> Option<VoiceEvent> {
        self.voiced += usize::from(tick.voiced);
        self.ticks.push_back(tick);
        if self.ticks.len() > WINDOW_TICKS {
            self.voiced -= self.ticks.pop_front().map_or(0, |t| usize::from(t.voiced));
        }
        if !self.is_heard && self.voiced >= HEARD_TICKS {
            self.is_heard = true;
            let voiced = || self.ticks.iter().filter(|t| t.voiced);
            let level_db = median(voiced().map(|t| t.level_db));
            let leads: Vec<f64> = voiced().filter_map(|t| t.lead_db).collect();
            let lead_db = (!leads.is_empty()).then(|| median(leads.into_iter()));
            return Some(VoiceEvent::Heard { player_id: self.player_id, level_db, lead_db });
        }
        if self.is_heard && self.voiced == 0 {
            self.is_heard = false;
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
