//! How late the microphones hear the song. For checks in which a generated voice sings: of a real singer it says nothing,
//! and nothing in the game uses it.

use uk_audio::mics::MicPace;
use uk_core::game::pitch_matching;
use uk_core::songs::{NoteTrack, NoteType};
use uk_core::timing::beat_math;

/// Of the song that is sung, or the last one.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Hearing {
    /// Notes whose pitch was heard, and when: see [`ToneLateness`].
    pub tones: u32,
    /// Notes whose pitch never came.
    pub not_heard: u32,
    /// 0 without a tone.
    pub median_ms: f64,
    pub highest_ms: f64,
    pub mic: MicPace,
}

/// From a note's start on the song's clock to the first pass in which the first singer's pitch fits it, as the scorer gets
/// both: the speaker, the air, the microphone and the analysis together, before any delay is taken off.
#[derive(Debug, Clone)]
pub struct ToneLateness {
    /// Start and pitch of the notes still to come, the next one last.
    to_come: Vec<(f64, i32)>,
    /// The clock has passed them, but nobody has heard them.
    awaited: Vec<(f64, i32)>,
    heard_ms: Vec<f64>,
    not_heard: u32,
}

impl ToneLateness {
    /// A note that comes later than this is not heard.
    pub const GIVE_UP_MS: f64 = 600.0;
    /// With its first pass later than this after its start (the song begins, or was skipped ahead) a note is left out.
    const LATE_PASS_MS: f64 = 50.0;
    const TOLERANCE_SEMITONES: f64 = 1.0;

    /// Rap and freestyle have no pitch to wait for.
    pub fn new(track: &NoteTrack, bpm: f64, gap_ms: f64) -> Self {
        let has_pitch = |note_type| matches!(note_type, NoteType::Normal | NoteType::Golden);
        let start_sec = |beat: i32| beat_math::seconds_at(f64::from(beat), bpm, gap_ms);
        let notes = track.all_notes().filter(|n| has_pitch(n.note_type));
        let mut to_come: Vec<_> = notes.map(|n| (start_sec(n.start_beat), n.us_pitch)).collect();
        to_come.sort_by(|a, b| b.0.total_cmp(&a.0));
        Self { to_come, awaited: vec![], heard_ms: vec![], not_heard: 0 }
    }

    /// One pass. `midi_note`: −1 = silence. Slowed down, a second of the song's clock takes longer; the result is real time.
    pub fn pass(&mut self, clock_sec: f64, speed: f64, midi_note: f64) {
        let late_ms = |start_sec: f64| (clock_sec - start_sec) * 1e3 / speed;
        let fits = |us_pitch| pitch_matching::matches(midi_note, us_pitch, Self::TOLERANCE_SEMITONES);
        self.awaited.retain(|&(start_sec, us_pitch)| {
            let ms = late_ms(start_sec);
            if ms > Self::GIVE_UP_MS {
                self.not_heard += 1;
                return false;
            }
            if fits(us_pitch) {
                self.heard_ms.push(ms);
                return false;
            }
            true
        });
        while let Some((start_sec, us_pitch)) = self.to_come.pop_if(|(start_sec, _)| *start_sec <= clock_sec) {
            // One that fits already is the tone before it, still ringing.
            if late_ms(start_sec) <= Self::LATE_PASS_MS && !fits(us_pitch) {
                self.awaited.push((start_sec, us_pitch));
            }
        }
    }

    /// The song jumps ahead: what was awaited does not come any more, and that is nobody's fault.
    pub fn skipped(&mut self) {
        self.awaited.clear();
    }

    pub fn result(&self, mic: MicPace) -> Hearing {
        let mut ms = self.heard_ms.clone();
        ms.sort_by(f64::total_cmp);
        let middle = |at: usize| ms.get(at).copied().unwrap_or_default();
        Hearing {
            tones: ms.len() as u32,
            not_heard: self.not_heard,
            median_ms: (middle(ms.len().saturating_sub(1) / 2) + middle(ms.len() / 2)) / 2.0,
            highest_ms: ms.last().copied().unwrap_or_default(),
            mic,
        }
    }
}
