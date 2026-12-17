use uk_core::timing::beat_math::{beat_at, seconds_at};

/// A note of the chart to hear. All places are samples of the song.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tone {
    pub start: i64,
    pub end: i64,
    pub hz: f64,
}

impl Tone {
    /// `us_pitch`: UltraStar's, 0 = C4.
    pub fn of_note(start_beat: f64, length_beats: f64, us_pitch: i32, bpm: f64, gap_ms: f64, rate: u32) -> Self {
        let sample = |beat: f64| sample_at(beat, bpm, gap_ms, rate);
        let hz = 440.0 * ((f64::from(us_pitch) + 60.0 - 69.0) / 12.0).exp2();
        Self { start: sample(start_beat), end: sample(start_beat + length_beats), hz }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Click {
    pub at: i64,
    /// The first beat of a bar.
    pub accent: bool,
}

/// The editor's metronome: a grid that need not start at beat 0, and the bars on it. In UltraStar beats, four to a
/// quarter note as a rule.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metronome {
    pub interval_beats: f64,
    pub offset_beats: f64,
    /// Some first beat of a bar, and how far it is to the next.
    pub downbeat_beat: f64,
    pub downbeat_interval_beats: f64,
}

impl Metronome {
    /// All clicks from the song's first sample to before `end_sample`.
    pub fn clicks(&self, bpm: f64, gap_ms: f64, rate: u32, end_sample: i64) -> Vec<Click> {
        if self.interval_beats.is_nan() || self.interval_beats <= 0.0 || bpm.is_nan() || bpm <= 0.0 {
            return vec![];
        }
        let first = ((beat_at(0.0, bpm, gap_ms) - self.offset_beats) / self.interval_beats - 1e-6).ceil() as i64;
        let click = |n: i64| {
            let beat = self.offset_beats + n as f64 * self.interval_beats;
            let bars = (beat - self.downbeat_beat) / self.downbeat_interval_beats;
            Click { at: sample_at(beat, bpm, gap_ms, rate), accent: (bars - bars.round()).abs() < 1e-3 }
        };
        (first..).map(click).take_while(|c| c.at < end_sample).collect()
    }
}

fn sample_at(beat: f64, bpm: f64, gap_ms: f64, rate: u32) -> i64 {
    (seconds_at(beat, bpm, gap_ms) * f64::from(rate)).round() as i64
}

/// What is heard on top of the song. Made outside the callback, and replaced as a whole when the chart changes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plan {
    pub(super) tones: Vec<Tone>,
    pub(super) clicks: Vec<Click>,
    /// Where the song has to be exact at reduced speed: every start of a tone and every click.
    pub(super) pins: Vec<i64>,
}

impl Plan {
    /// Only what is to be heard: at reduced speed, each tone and click costs the song a little smoothness.
    pub fn new(mut tones: Vec<Tone>, mut clicks: Vec<Click>) -> Self {
        tones.sort_by_key(|t| t.start);
        clicks.sort_by_key(|c| c.at);
        let mut pins: Vec<i64> = tones.iter().map(|t| t.start).chain(clicks.iter().map(|c| c.at)).collect();
        pins.sort_unstable();
        pins.dedup();
        Self { tones, clicks, pins }
    }
}
