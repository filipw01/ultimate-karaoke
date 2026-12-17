use uk_audio::editor::{PITCH_LINE_HOP, pitch_line, vocal_trace};
use uk_audio::mics::MicPipeline;
use uk_core::players::MicChannelSide::Mono;

use crate::support::{SUNG, process, singer};

const RATE: u32 = 44100;

#[test]
fn the_line_follows_the_voice() {
    let frames = pitch_line(&singer(f64::from(RATE), 10.0), RATE);
    let mut heard = 0;
    for f in &frames {
        let note = (f.time_sec / 0.5) as usize;
        let into = f.time_sec % 0.5;
        // Well inside a note, and not one of the whispered ones.
        if (0.08..0.33).contains(&into) && note % 3 != 2 {
            heard += 1;
            assert!((f.midi - SUNG[note % SUNG.len()]).abs() < 0.5, "{f:?} in note {note}");
            assert!(f.clarity >= 0.9);
        }
    }
    let possible = 10.0 * 0.5 * (2.0 / 3.0) * f64::from(RATE) / PITCH_LINE_HOP as f64;
    assert!(heard as f64 > 0.9 * possible, "{heard} of {possible}");
    assert!(frames.windows(2).all(|w| w[0].time_sec < w[1].time_sec));
}

#[test]
fn it_hears_what_the_game_hears() {
    // The same window through the game's pipeline gives the same frequency, to the last bit.
    let song = singer(f64::from(RATE), 3.0);
    let line = pitch_line(&song, RATE);
    let frame = line.iter().find(|f| f.time_sec > 0.2).unwrap();
    let start = ((frame.time_sec * f64::from(RATE)).round() as usize) - 1024;
    let mut pipeline = MicPipeline::new(1, Mono, f64::from(RATE));
    pipeline.input().set_threshold(0.0);
    process(pipeline.input(), &song[start..start + 2048], 1);
    assert_eq!(pipeline.analyze().frequency_hz.to_bits(), frame.frequency_hz.to_bits());
}

#[test]
fn the_trace_is_a_steady_note_every_25_ms() {
    let frames = vocal_trace(&singer(f64::from(RATE), 10.0), RATE);
    assert!(frames.iter().all(|f| ((f.time_sec / 0.025).round() * 0.025 - f.time_sec).abs() < 1e-9));
    for f in &frames {
        let note = (f.time_sec / 0.5) as usize;
        // The window starts at the frame's time; five frames later the median has settled.
        if (0.15..0.3).contains(&(f.time_sec % 0.5)) && note % 3 != 2 {
            assert_eq!(SUNG[note % SUNG.len()] as i32, f.midi_note, "{f:?}");
        }
    }
    assert!(frames.len() > 150, "{}", frames.len());
}

#[test]
fn silence_and_too_short_files_give_nothing() {
    assert!(pitch_line(&vec![0.0; 44100], RATE).is_empty());
    assert!(pitch_line(&[0.1; 100], RATE).is_empty());
    assert!(vocal_trace(&vec![0.0; 44100], RATE).is_empty());
}
