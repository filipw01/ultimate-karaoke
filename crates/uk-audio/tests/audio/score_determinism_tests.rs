//! A recorded performance scores the same every time, and whatever blocks the driver cut it into.

use uk_audio::mics::{GATE_BLOCK, MicPipeline};
use uk_core::game::{Difficulty, PlayerScorer};
use uk_core::players::MicChannelSide::Mono;
use uk_core::songs::{LyricLine, Note, NoteTrack, NoteType};
use uk_core::timing::beat_math::beat_at;

use crate::support::{SUNG, process, singer};

const RATE: f64 = 44100.0;
/// Half a second is ten beats: 60 / (bpm · 4) = 0.05 s.
const BPM: f64 = 300.0;
const MIC_DELAY_SEC: f64 = 0.06;

/// What [`singer`] sings, ten notes a line; every fifth note is a semitone and a half off, every seventh golden.
fn chart(seconds: usize) -> NoteTrack {
    let notes: Vec<Note> = (0..seconds as i32 * 2)
        .map(|n| {
            let sung = SUNG[n as usize % SUNG.len()] as i32 - 60;
            let kind = if n % 7 == 3 { NoteType::Golden } else { NoteType::Normal };
            Note::new(kind, n * 10, 8, if n % 5 == 4 { sung + 3 } else { sung }, "la")
        })
        .collect();
    NoteTrack::new(0, notes.chunks(10).map(|line| LyricLine::new(line[0].start_beat, line.to_vec())).collect())
}

/// The score, and the beat and note of every judgement.
fn perform(recording: &[f32], track: &NoteTrack, block: usize) -> (i32, Vec<(i32, u64)>) {
    let mut pipeline = MicPipeline::new(1, Mono, RATE);
    let mut scorer = PlayerScorer::new(1, track.clone(), Difficulty::Medium);
    let (mut at, mut next, mut judged) = (0, GATE_BLOCK as i64 * 3, vec![]);
    for samples in recording.chunks(block) {
        process(pipeline.input(), samples, 1);
        at += samples.len() as i64;
        while at >= next {
            let note = pipeline.analyze_at(next).midi_note;
            let beat = beat_at(next as f64 / RATE - MIC_DELAY_SEC, BPM, 0.0);
            judged.push((scorer.evaluate(note, beat).beat, note.to_bits()));
            next += GATE_BLOCK as i64 * 3;
        }
    }
    (scorer.score(), judged)
}

#[test]
fn the_same_recording_gives_the_same_score() {
    let recording = singer(RATE, 20.0);
    let track = chart(20);
    let first = perform(&recording, &track, 480);
    let max = uk_core::game::score_rules::max_score(&track);
    assert!(first.0 > max / 3 && first.0 < max, "a score worth comparing: {} of {max}", first.0);
    for _ in 0..20 {
        assert_eq!(first, perform(&recording, &track, 480));
    }
    for block in [1, 64, 96, 256, 441, 512, 1024, 2000] {
        assert_eq!(first, perform(&recording, &track, block), "blocks of {block}");
    }
}
