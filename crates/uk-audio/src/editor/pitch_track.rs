//! The pitch of a whole file, with the detector the game listens with.

use std::collections::VecDeque;
use std::thread;

use serde::Serialize;
use uk_core::game::pitch_matching::hz_to_midi;

use crate::dsp::YinDetector;
use crate::mics::{ANALYSIS_WINDOW, MIN_CLARITY, is_silent};

/// Samples from one point of the pitch line to the next (12 ms at 44.1 kHz).
pub const PITCH_LINE_HOP: usize = 512;
/// From one point of the vocal trace to the next.
pub const TRACE_STEP_SEC: f64 = 0.025;
const TRACE_MEDIAN_OF: usize = 5;
/// Leaves the rest of the computer to the engine and the interface.
const MAX_THREADS: usize = 4;

/// A point of the pitch line.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PitchFrame {
    /// The middle of the window it was read from.
    pub time_sec: f64,
    /// With cents.
    pub midi: f64,
    pub frequency_hz: f64,
    pub clarity: f64,
}

/// A point of the vocal trace: what a singer's bar would show.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TraceFrame {
    pub time_sec: f64,
    pub midi_note: i32,
}

/// The pitch as it is, every 512 samples, where there is one.
pub fn pitch_line(samples: &[f32], rate: u32) -> Vec<PitchFrame> {
    let starts: Vec<usize> = (0..).map(|n| n * PITCH_LINE_HOP).take_while(|s| s + ANALYSIS_WINDOW <= samples.len()).collect();
    let middle = |start: usize| (start + ANALYSIS_WINDOW / 2) as f64 / f64::from(rate);
    let frames = starts.iter().zip(detect(samples, rate, &starts)).filter_map(|(start, found)| {
        let (frequency_hz, clarity) = found?;
        Some(PitchFrame { time_sec: middle(*start), midi: hz_to_midi(frequency_hz), frequency_hz, clarity })
    });
    frames.collect()
}

/// Whole notes every 25 ms, smoothed over the last five with a pitch. A pause starts anew.
pub fn vocal_trace(samples: &[f32], rate: u32) -> Vec<TraceFrame> {
    let start = |n: usize| (n as f64 * TRACE_STEP_SEC * f64::from(rate)).round() as usize;
    let starts: Vec<usize> = (0..).map(start).take_while(|s| s + ANALYSIS_WINDOW <= samples.len()).collect();
    let mut last = VecDeque::with_capacity(TRACE_MEDIAN_OF + 1);
    let mut trace = vec![];
    for (n, found) in detect(samples, rate, &starts).into_iter().enumerate() {
        let Some((frequency_hz, _)) = found else {
            last.clear();
            continue;
        };
        last.push_back(hz_to_midi(frequency_hz));
        if last.len() > TRACE_MEDIAN_OF {
            last.pop_front();
        }
        let mut sorted: Vec<f64> = last.iter().copied().collect();
        sorted.sort_by(f64::total_cmp);
        trace.push(TraceFrame { time_sec: n as f64 * TRACE_STEP_SEC, midi_note: sorted[sorted.len() / 2].round() as i32 });
    }
    trace
}

/// Frequency and clarity of the window at each start, `None` where nothing is sung.
fn detect(samples: &[f32], rate: u32, starts: &[usize]) -> Vec<Option<(f64, f64)>> {
    let threads = thread::available_parallelism().map_or(1, usize::from).min(MAX_THREADS);
    let part = starts.len().div_ceil(threads).max(1);
    let detect_part = |starts: &[usize]| -> Vec<_> {
        let mut yin = YinDetector::new(ANALYSIS_WINDOW, f64::from(rate));
        let one = |start: &usize| {
            let window = &samples[*start..start + ANALYSIS_WINDOW];
            let (frequency_hz, clarity) = yin.detect(window);
            (frequency_hz > 0.0 && clarity >= MIN_CLARITY && !is_silent(window)).then_some((frequency_hz, clarity))
        };
        starts.iter().map(one).collect()
    };
    thread::scope(|scope| {
        let parts: Vec<_> = starts.chunks(part).map(|starts| scope.spawn(|| detect_part(starts))).collect();
        parts.into_iter().flat_map(|p| p.join().expect("the detector does not panic")).collect()
    })
}
