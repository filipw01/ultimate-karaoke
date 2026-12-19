use std::sync::Arc;

use uk_core::game::PitchRingBuffer;
use uk_core::game::pitch_matching::hz_to_midi;
use uk_core::players::MicChannelSide;

use super::MicInput;
use crate::dsp::YinDetector;

/// Samples the pitch is read from (43 ms at 48 kHz).
pub const ANALYSIS_WINDOW: usize = 2048;
/// Below this YIN's answer is noise or a consonant.
pub(crate) const MIN_CLARITY: f64 = 0.9;
/// Results the note is smoothed over.
const MEDIAN_OF: usize = 5;

/// One player's pitch at one moment, as the scorer takes it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PitchSample {
    pub player_id: i32,
    /// Smoothed, whole semitones; −1 = no pitch.
    pub midi_note: f64,
    pub frequency_hz: f64,
    pub clarity: f64,
    pub level_rms: f64,
    /// The input gain `level_rms` was measured with: `level_rms / input_gain` is what reached the microphone.
    pub input_gain: f64,
}

/// One player's signal chain. Its first half, [`MicInput`], runs in the audio callback; this one reads the pitch on a
/// worker thread: window → YIN → median.
pub struct MicPipeline {
    input: Arc<MicInput>,
    window: Vec<f32>,
    yin: YinDetector,
    smoother: PitchRingBuffer,
}

impl MicPipeline {
    pub fn new(player_id: i32, channel: MicChannelSide, sample_rate_hz: f64) -> Self {
        Self {
            input: Arc::new(MicInput::new(player_id, channel, sample_rate_hz)),
            window: vec![0.0; ANALYSIS_WINDOW],
            yin: YinDetector::new(ANALYSIS_WINDOW, sample_rate_hz),
            smoother: PitchRingBuffer::new(MEDIAN_OF),
        }
    }

    pub fn input(&self) -> &Arc<MicInput> {
        &self.input
    }

    /// The pitch now. Call it every 33 ms: the smoothing counts calls.
    pub fn analyze(&mut self) -> PitchSample {
        self.analyze_at(self.input.total_written())
    }

    /// The pitch at a sample of the stream, up to half a second back: the same for the same recording, whenever it is
    /// asked and however the driver cut it into blocks.
    pub fn analyze_at(&mut self, end_sample: i64) -> PitchSample {
        let (player_id, input_gain) = (self.input.player_id(), self.input.input_gain());
        let level_rms = self.input.level_rms_at(end_sample);
        if !self.input.read_gated(end_sample, &mut self.window) {
            return PitchSample { player_id, midi_note: -1.0, frequency_hz: 0.0, clarity: 0.0, level_rms, input_gain };
        }
        let (frequency_hz, clarity) = self.yin.detect(&self.window);
        let voiced = frequency_hz > 0.0 && clarity >= MIN_CLARITY && !is_silent(&self.window);
        self.smoother.push(if voiced { hz_to_midi(frequency_hz).round_ties_even() } else { -1.0 });
        PitchSample { player_id, midi_note: self.smoother.median(), frequency_hz, clarity, level_rms, input_gain }
    }

    /// Instead of [`analyze`](Self::analyze) while the device is gone: no note and no level.
    pub fn silence(&mut self) -> PitchSample {
        self.reset();
        self.input.silence();
        let (player_id, input_gain) = (self.input.player_id(), self.input.input_gain());
        PitchSample { player_id, midi_note: -1.0, frequency_hz: 0.0, clarity: 0.0, level_rms: 0.0, input_gain }
    }

    /// Forgets the notes before: for a new song.
    pub fn reset(&mut self) {
        self.smoother.reset();
    }
}

/// A gated window must not produce a pitch: zeros repeat "perfectly" with any period.
pub(crate) fn is_silent(window: &[f32]) -> bool {
    window.iter().step_by(64).all(|s| *s == 0.0)
}
