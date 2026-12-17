//! Sings a recorded file through everything but the devices: microphone → pitch → score → the messages of the singers'
//! screen. Twice, to see that the result is the same.
//!
//! `cargo run -p uk-app --example sing -- <chart.txt> [voice.wav] [--messages]`
//!
//! The voice has to begin with the song. Without one the chart is sung by a generated voice, a little flat.

#[path = "../tests/app/voice.rs"]
mod voice;

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

use uk_app::rehearsal::{Recording, sing};
use uk_audio::editor::decode;
use uk_audio::wav::WavWriter;
use uk_core::game::{Difficulty, Singer};
use uk_core::screens::GameMessage;
use uk_core::songs::Song;
use uk_core::songs::ultrastar_parser::{parse_notes, parse_song};
use uk_store::read_chart;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (flags, files): (Vec<String>, Vec<String>) = std::env::args().skip(1).partition(|a| a.starts_with("--"));
    let chart = files.first().ok_or("which chart? sing <chart.txt> [voice.wav] [--messages]")?;
    let text = read_chart(Path::new(chart))?;
    let song = parse_song(chart, "example", &text).ok_or("this is no song")?;
    let song = Song { notes: Some(parse_notes(&text)), ..song };
    let tracks = song.notes.clone().filter(|t| !t.is_empty()).ok_or("this song has no notes")?;

    let folder = tempfile::tempdir()?;
    let file = match files.get(1) {
        Some(file) => file.into(),
        None => {
            let file = folder.path().join("voice.wav");
            let last = tracks[0].lines.iter().map(|l| l.end_beat()).max().unwrap_or(0);
            let seconds = uk_core::timing::beat_math::seconds_at(f64::from(last), song.bpm, song.gap_ms) + 1.0;
            let mut wav = WavWriter::create(&file, 44100, 1)?;
            wav.write(&voice::sing(&tracks[0], song.bpm, song.gap_ms, 44100, seconds, -30.0))?;
            wav.finish()?;
            file
        }
    };
    let audio = decode(&file)?;
    let [samples, _] = audio.channels;
    let recording = Recording { rate: audio.rate, samples };

    let mut performances = vec![];
    for _ in 0..2 {
        let began = Instant::now();
        let singer = Singer { player_id: 1, voice: 0 };
        let recordings = BTreeMap::from([(1, recording.clone())]);
        let told = sing(song.clone(), None, vec![singer], recordings, Difficulty::Medium)?;
        let messages = told.iter().map(|t| Ok((t.at_sec, serde_json::to_string(&t.message)?)));
        performances.push(messages.collect::<Result<Vec<_>, serde_json::Error>>()?);
        for told in &told {
            if let GameMessage::Score(score) = &told.message {
                let rows: Vec<String> = score.rows.iter().map(|r| format!("{} of {}", r.score, r.possible_score)).collect();
                println!("{} – {}: {}", song.artist, song.title, rows.join(", "));
            }
        }
        println!("{} messages in {:.2} s", told.len(), began.elapsed().as_secs_f64());
    }
    if flags.iter().any(|f| f == "--messages") {
        performances[0].iter().for_each(|(at_sec, json)| println!("{at_sec:8.3} {json}"));
    }
    println!("{}", if performances[0] == performances[1] { "the same both times" } else { "NOT the same" });
    Ok(())
}
