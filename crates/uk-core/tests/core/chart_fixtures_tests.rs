//! `fixtures/charts/`: the same charts for the app's three parsers (here, TypeScript, Python). Its README describes the
//! format; `differs.dj` is where Ultrastar DJ, and so this parser, reads something else than the other two.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use uk_core::songs::chart_text;
use uk_core::songs::ultrastar_parser::{parse_notes, parse_song};
use uk_core::songs::value_list::{self, TAG_SEPARATORS};
use uk_core::songs::{NoteTrack, Song};

/// Files Ultrastar DJ cannot read, or reads with wrong letters, because of their encoding or line ends.
const FIXED_HERE: [&str; 3] = ["encoding-cp1252", "encoding-utf16le-no-bom", "line-endings-cr."];

#[test]
fn every_chart_is_read_as_expected() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/charts");
    let mut charts: Vec<PathBuf> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "txt"))
        .collect();
    charts.sort();
    assert!(!charts.is_empty(), "no charts in {}", folder.display());

    let problems: Vec<String> = charts.iter().flat_map(|chart| problems(chart)).collect();

    assert!(problems.is_empty(), "{} differences in {} charts:\n{}", problems.len(), charts.len(), problems.join("\n"));
}

fn problems(chart: &Path) -> Vec<String> {
    let name = chart.file_name().unwrap().to_string_lossy();
    let want = expected(&chart.with_extension("expected.json"));
    let text = chart_text::decode(&std::fs::read(chart).unwrap());
    let song = parse_song(&chart.to_string_lossy(), "fixtures", &text);

    let readable = want.get("readable") != Some(&json!(false));
    let Some(song) = song.filter(|_| readable) else {
        return if readable { vec![format!("{name}: no song")] } else { Vec::new() };
    };

    let compare =
        |what: &str, got: Value, want: Value| (got != want).then(|| format!("{name}: {what}: got {got}, expected {want}"));
    [
        compare("read", read_by_parser(&song), read_expected(&want["read"])),
        compare("tracks", tracks_by_parser(&parse_notes(&text)), tracks_expected(&want["tracks"])),
        compare("is_duet", json!(song.is_duet), json!(want["tracks"].as_array().unwrap().len() > 1)),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The shared expectation with the entries of `differs.dj` put in: "read.bpm" is a path, null takes the field out.
fn expected(path: &Path) -> Value {
    let mut want: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let name = path.file_name().unwrap().to_string_lossy();
    if FIXED_HERE.iter().any(|fixed| name.starts_with(fixed)) {
        return want;
    }

    let Some(differs) = want["differs"]["dj"].as_object().cloned() else { return want };
    for (dotted, value) in differs {
        let (parent, field) = match dotted.rsplit_once('.') {
            Some((parents, field)) => (want.pointer_mut(&format!("/{}", parents.replace('.', "/"))).unwrap(), field),
            None => (&mut want, dotted.as_str()),
        };
        let parent = parent.as_object_mut().unwrap();
        if value.is_null() {
            parent.remove(field);
        } else {
            parent.insert(field.to_owned(), value);
        }
    }

    want
}

/// What the headers mean, in the fixtures' names. Fields without a value are left out.
fn read_by_parser(song: &Song) -> Value {
    let file = |path: &Option<String>| path.as_ref().map(|p| Path::new(p).file_name().unwrap().to_string_lossy().into_owned());
    let tags: Vec<&str> = value_list::split(song.tags.as_deref(), TAG_SEPARATORS)
        .filter(|tag| !tag.eq_ignore_ascii_case(Song::DRAFT_TAG))
        .collect();
    without_nulls(json!({
        "title": song.title,
        "artist": song.artist,
        "bpm": song.bpm,
        "gapMs": song.gap_ms,
        "audioFile": file(&song.audio_path),
        "vocalsFile": file(&song.vocals_path),
        "instrumentalFile": file(&song.instrumental_path),
        "coverFile": file(&song.cover_path),
        "backgroundFile": file(&song.background_path),
        "videoFile": file(&song.video_path),
        "youtubeId": song.youtube_id,
        "videoGapSec": song.video_gap_sec,
        "startSec": song.start_sec,
        "endMs": song.end_ms,
        "year": song.year,
        "language": song.language,
        "genre": song.genre,
        "edition": song.edition,
        "creator": song.creator,
        "comment": song.comment,
        "tags": tags,
        "draft": song.is_draft(),
        "singers": (song.voice1.is_some() || song.voice2.is_some()).then(|| json!({ "p1": song.voice1, "p2": song.voice2 })),
    }))
}

/// The same fields with their defaults. `relative` is compared nowhere else: a [`Song`] does not say it.
fn read_expected(read: &Value) -> Value {
    let mut fields = Map::from_iter([
        ("bpm".to_owned(), json!(120.0)),
        ("gapMs".to_owned(), json!(0.0)),
        ("tags".to_owned(), json!([])),
        ("draft".to_owned(), json!(false)),
    ]);
    for (field, value) in read.as_object().unwrap().iter().filter(|(field, _)| *field != "relative") {
        let is_decimal = ["bpm", "gapMs", "videoGapSec", "startSec", "endMs"].contains(&field.as_str());
        let value = if is_decimal { json!(value.as_f64().unwrap()) } else { value.clone() };
        fields.insert(field.clone(), value);
    }

    Value::Object(fields)
}

fn without_nulls(value: Value) -> Value {
    let Value::Object(fields) = value else { return value };
    fields.into_iter().filter(|(_, value)| !value.is_null()).collect()
}

/// Every track as its singer and its lines: start beat and notes.
fn tracks_by_parser(tracks: &[NoteTrack]) -> Value {
    let one_voice = tracks.len() == 1;
    let track = |t: &NoteTrack| {
        let lines = t.lines.iter().map(|line| {
            let notes = line.notes.iter().map(|n| {
                json!({
                    "type": lower_first(&format!("{:?}", n.note_type)),
                    "startBeat": n.start_beat,
                    "duration": n.length_beats,
                    "pitch": n.us_pitch,
                    "syllable": n.syllable,
                })
            });
            json!({ "startBeat": line.start_beat, "notes": notes.collect::<Vec<_>>() })
        });
        json!({ "singer": (!one_voice).then_some(t.player + 1), "lines": lines.collect::<Vec<_>>() })
    };
    tracks.iter().map(track).collect()
}

/// The elements as lines: a break ends a line and says where the next one starts; a line without notes is dropped.
fn tracks_expected(tracks: &Value) -> Value {
    let track = |t: &Value| {
        let (mut lines, mut notes, mut start_beat) = (Vec::new(), Vec::new(), json!(0));
        let end = json!({ "type": "break", "startBeat": 0 });
        for element in t["elements"].as_array().unwrap().iter().chain([&end]) {
            if element["type"] != "break" {
                notes.push(element.clone());
                continue;
            }

            if !notes.is_empty() {
                lines.push(json!({ "startBeat": start_beat, "notes": std::mem::take(&mut notes) }));
            }
            start_beat = element["startBeat"].clone();
        }

        json!({ "singer": t["singer"], "lines": lines })
    };
    tracks.as_array().unwrap().iter().map(track).collect()
}

fn lower_first(name: &str) -> String {
    name[..1].to_lowercase() + &name[1..]
}
