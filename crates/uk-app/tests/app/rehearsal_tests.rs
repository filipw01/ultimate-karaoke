use std::collections::BTreeMap;
use std::f64::consts::TAU;

use uk_app::RECOGNITION_MS;
use uk_app::rehearsal::{Recording, Told, sing};
use uk_audio::mics::{GATE_BLOCK, MicPipeline};
use uk_core::game::{Difficulty, Singer};
use uk_core::players::MicChannelSide;
use uk_core::screens::GameMessage;
use uk_core::songs::Song;
use uk_core::songs::ultrastar_parser::{parse_notes, parse_song};

use crate::voice;

const RATE: u32 = 44100;
/// As `uk-audio`'s engine.
const READ_EVERY_SEC: f64 = 0.033;

fn fixture(name: &str) -> Song {
    let path = [env!("CARGO_MANIFEST_DIR"), "../../fixtures/charts", name].join("/");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    Song { notes: Some(parse_notes(&text)), ..parse_song(&path, "fixtures", &text).unwrap() }
}

/// Player 1 sings what is written, player 2 a semitone and a half beside it.
fn perform(name: &str, difficulty: Difficulty) -> Vec<Told> {
    let song = fixture(name);
    let tracks = song.notes.clone().unwrap();
    let voice = |track: usize, cents| {
        let samples = voice::sing(&tracks[track.min(tracks.len() - 1)], song.bpm, song.gap_ms, RATE, 60.0, cents);
        Recording { rate: RATE, samples }
    };
    let recordings = BTreeMap::from([(1, voice(0, 0.0)), (2, voice(1, 150.0))]);
    let second = tracks.len() as i32 - 1;
    let singers = vec![Singer { player_id: 1, voice: 0 }, Singer { player_id: 2, voice: second }];
    sing(song, None, singers, recordings, difficulty).unwrap()
}

fn rows(told: &[Told]) -> Vec<(i32, i32)> {
    let score = told.iter().find_map(|t| if let GameMessage::Score(s) = &t.message { Some(s) } else { None });
    score.unwrap().rows.iter().map(|r| (r.score, r.possible_score)).collect()
}

#[test]
fn the_same_recordings_give_the_same_messages_and_scores() {
    for name in ["encoding-utf8.txt", "note-types.txt", "duet-p1-p2.txt"] {
        let first = perform(name, Difficulty::Medium);
        let again = perform(name, Difficulty::Medium);
        assert_eq!(first, again, "{name}");
        let json = |told: &[Told]| told.iter().map(|t| serde_json::to_string(&t.message).unwrap()).collect::<Vec<_>>();
        assert_eq!(json(&first), json(&again), "{name}");
        let rows = rows(&first);
        println!("{name}: {rows:?}, {} messages", first.len());
        assert_eq!(2, rows.len());
        assert!(rows[0].0 > 0, "{name}: {rows:?}");
    }
}

#[test]
fn who_sings_right_gets_nearly_everything() {
    let chart: String = (0..40).map(|n| format!(": {} 14 {} la\n", n * 16, [0, 4, 7, 12, 5][n % 5])).collect();
    let text = format!("#TITLE:T\n#ARTIST:A\n#MP3:a.mp3\n#BPM:120\n#GAP:500\n{chart}E\n");
    let song = Song { notes: Some(parse_notes(&text)), ..parse_song("/a.txt", "a", &text).unwrap() };
    let track = song.notes.clone().unwrap()[0].clone();
    let voice = |cents| Recording { rate: RATE, samples: voice::sing(&track, song.bpm, song.gap_ms, RATE, 90.0, cents) };
    let recordings = BTreeMap::from([(1, voice(0.0)), (2, voice(600.0))]);
    let singers = vec![Singer { player_id: 1, voice: 0 }, Singer { player_id: 2, voice: 0 }];
    let told = sing(song, None, singers, recordings, Difficulty::Hard).unwrap();
    let rows = rows(&told);
    println!("{rows:?}");
    assert!(rows[0].0 * 100 >= rows[0].1 * 93, "{rows:?}");
    assert!(rows[1].0 * 100 < rows[1].1 * 5, "{rows:?}");
}

/// What calibrating measures besides the way there: a tone after silence, read every 33 ms at any moment of it.
#[test]
fn the_analysis_takes_as_long_as_the_editor_thinks() {
    let rate = 48000.0;
    let mut delays = vec![];
    for to in [57.0, 60.0, 64.0, 69.0] {
        for phase in 0..8 {
            let change = rate as usize + phase * 211;
            let samples: Vec<f32> = (0..2 * rate as usize)
                .map(|i| {
                    let angle = TAU * 440.0 * ((to - 69.0f64) / 12.0).exp2() * i as f64 / rate;
                    if i < change { 0.0 } else { (0.3 * angle.sin()) as f32 }
                })
                .collect();
            let mut pipeline = MicPipeline::new(1, MicChannelSide::Mono, rate);
            pipeline.input().set_threshold(0.0);
            let mut scratch = [0f32; GATE_BLOCK];
            let period = (READ_EVERY_SEC * rate) as usize;
            let mut next = period;
            for (block, n) in samples.as_chunks::<GATE_BLOCK>().0.iter().zip(1..) {
                pipeline.input().process(block, GATE_BLOCK, 1, &mut scratch);
                if n * GATE_BLOCK < next {
                    continue;
                }
                next += period;
                if pipeline.analyze().midi_note == to {
                    delays.push((n * GATE_BLOCK - change) as f64 / rate * 1e3);
                    break;
                }
            }
        }
    }
    assert_eq!(32, delays.len());
    let mean = delays.iter().sum::<f64>() / delays.len() as f64;
    println!("recognised after {mean:.1} ms");
    assert!((mean - RECOGNITION_MS).abs() < 12.0, "{mean} ms: {delays:?}");
}
