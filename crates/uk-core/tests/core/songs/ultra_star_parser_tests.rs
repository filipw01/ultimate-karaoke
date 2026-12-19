use std::path::Path;

use uk_core::songs::ultrastar_parser::{parse_header, parse_notes, parse_song};
use uk_core::songs::{NoteType, Song};

const SAMPLE: &str = "\
#TITLE:Test Song
#ARTIST:Tester
#BPM:300,5
#GAP:16528
#MP3:song.mp3
#VIDEO:clip.mp4
#COVER:co.jpg
#VIDEOGAP:19,5
#END:120000
#YEAR:1999
#LANGUAGE:English
: -466 4 5 Hel
: -460 4 7 lo\u{20}
*  0 8 12 world
- 10
F 12 4 0 free
R 16 4 0 rap
G 20 4 0 grap
E
";

#[test]
fn parse_header_handles_comma_decimals_and_units() {
    let h = parse_header(SAMPLE);

    assert_eq!(Some("Test Song"), h.title.as_deref());
    assert_eq!(Some(300.5), h.bpm);
    assert_eq!(Some(16528.0), h.gap_ms);
    assert_eq!(Some(19.5), h.video_gap_sec);
    assert_eq!(Some(120000.0), h.end_ms);
    assert_eq!(Some(1999), h.year);
    assert_eq!(Some("clip.mp4"), h.video.as_deref());
    assert_eq!(None, h.youtube_id);
}

#[test]
fn parse_header_preview_start_and_medley_start() {
    let h = parse_header("#TITLE:a\n#ARTIST:b\n#PREVIEWSTART:42,5\n#MEDLEYSTARTBEAT:1234\n");

    assert_eq!(Some(42.5), h.preview_start_sec);
    assert_eq!(Some(1234), h.medley_start_beat);
    assert_eq!(None, parse_header("#TITLE:a\n#ARTIST:b\n#MEDLEYSTARTBEAT:soon\n").medley_start_beat);
}

#[test]
fn parse_header_video_tag_with_youtube_becomes_youtube_id() {
    for tag in [
        "#VIDEO:https://www.youtube.com/watch?v=dQw4w9WgXcQ",
        "#VIDEO:https://youtu.be/dQw4w9WgXcQ",
        "#YOUTUBE:dQw4w9WgXcQ",
        "#VIDEO:dQw4w9WgXcQ",
        "#VIDEO:a=dQw4w9WgXcQ,co=cover-5849d589864f0.jpg,bg=bg-5467c92bb8e04.jpg",
        "#VIDEO:v=dQw4w9WgXcQ",
        "#VIDEO:co=cover.jpg,a=dQw4w9WgXcQ",
    ] {
        let h = parse_header(&format!("#TITLE:a\n#ARTIST:b\n{tag}\n"));

        assert_eq!(Some("dQw4w9WgXcQ"), h.youtube_id.as_deref(), "{tag}");
        assert_eq!(None, h.video, "{tag}");
    }
}

#[test]
fn parse_header_audio_tag_is_alias_for_mp3() {
    assert_eq!(Some("x.m4a"), parse_header("#AUDIO:x.m4a\n").mp3.as_deref());
}

#[test]
fn parse_header_relative_is_detected() {
    assert!(parse_header("#RELATIVE:yes\n").relative);
}

#[test]
fn parse_notes_keeps_negative_beats_and_syllable_spaces() {
    let tracks = parse_notes(SAMPLE);

    let [t] = &tracks[..] else { panic!("one track") };
    assert_eq!(2, t.lines.len());
    let first = &t.lines[0];
    assert_eq!(-466, first.notes[0].start_beat);
    assert_eq!(-466, first.first_note_beat());
    assert_eq!(0, first.start_beat); // parser default for the first line — that is why first_note_beat exists
    assert_eq!("Hel", first.notes[0].syllable);
    assert_eq!("lo ", first.notes[1].syllable); // trailing space = word boundary
    assert_eq!(NoteType::Golden, first.notes[2].note_type);
    assert_eq!(12, first.notes[2].us_pitch);
}

#[test]
fn parse_notes_second_line_starts_at_line_break_beat_and_parses_all_types() {
    let second = &parse_notes(SAMPLE)[0].lines[1];

    assert_eq!(10, second.start_beat);
    assert_eq!(
        vec![NoteType::Freestyle, NoteType::Rap, NoteType::RapGolden],
        second.notes.iter().map(|n| n.note_type).collect::<Vec<_>>()
    );
}

#[test]
fn parse_notes_type_letter_with_colon_is_the_same_note_type() {
    // Some editors write freestyle as "F:" (seen in "Ben Harper - Golden Rapnotes"); the notes were dropped.
    let tracks = parse_notes(": 0 1 2 I \nF: 25 6 7 you \nR: 40 2 3 rap\nE\n");

    let notes = &tracks[0].lines[0].notes;
    assert_eq!(vec![NoteType::Normal, NoteType::Freestyle, NoteType::Rap], notes.iter().map(|n| n.note_type).collect::<Vec<_>>());
    assert_eq!((25, 6, 7, "you "), (notes[1].start_beat, notes[1].length_beats, notes[1].us_pitch, notes[1].syllable.as_str()));
}

#[test]
fn parse_notes_duet_produces_two_tracks() {
    let tracks = parse_notes("P1\n: 0 2 0 a\n- 4\nP2\n: 8 2 0 b\nE\n");

    assert_eq!(2, tracks.len());
    assert_eq!(0, tracks[0].player);
    assert_eq!(1, tracks[1].player);
    assert_eq!("b", tracks[1].lines[0].notes[0].syllable);
}

#[test]
fn parse_notes_cr_lf_does_not_leak_carriage_return_into_syllable() {
    let tracks = parse_notes(": 0 2 0 hi\r\n: 2 2 0 there\r\nE\r\n");

    assert_eq!("hi", tracks[0].lines[0].notes[0].syllable);
}

#[test]
fn parse_song_resolves_sibling_paths_and_filters_video_extensions() {
    let folder = Path::new("songs").join("A - B");
    let in_folder = |file: &str| folder.join(file).to_string_lossy().into_owned();

    let song = parse_song(&in_folder("a.txt"), "src1", SAMPLE).unwrap();

    assert_eq!(format!("src1::{}", in_folder("a.txt")), song.id);
    assert_eq!(Some(in_folder("song.mp3")), song.audio_path);
    assert_eq!(Some(in_folder("clip.mp4")), song.video_path);
    assert_eq!(Some(19.5), song.video_gap_sec);
}

/// Not from C#: DJ dropped these.
#[test]
fn a_divx_video_is_a_video_too() {
    let folder = Path::new("songs").join("A - B");
    let in_folder = |file: &str| folder.join(file).to_string_lossy().into_owned();

    let song = parse_song(&in_folder("a.txt"), "s", "#TITLE:t\n#ARTIST:a\n#MP3:a.mp3\n#VIDEO:clip.DivX\n").unwrap();

    assert_eq!(Some(in_folder("clip.DivX")), song.video_path);
}

#[test]
fn parse_song_missing_title_returns_null() {
    assert_eq!(None, parse_song("/x.txt", "s", "#ARTIST:only\n"));
}

#[test]
fn parse_song_defaults_bpm_when_missing() {
    assert_eq!(120.0, parse_song("/x.txt", "s", "#TITLE:t\n#ARTIST:a\n").unwrap().bpm);
}

#[test]
fn duet_singer_names_are_read() {
    for tags in [
        "#P1:Bradley Cooper\n#P2:Lady Gaga\n",                            // newer files
        "#DUETSINGERP1:Bradley Cooper\n#DUETSINGERP2:Lady Gaga\n",        // older files
        "#VIDEO:v=bo_efYhYU2A,co=x.jpg,p1=Bradley Cooper,p2=Lady Gaga\n", // USDB: inside #VIDEO
    ] {
        let h = parse_header(&format!("#TITLE:Shallow\n#ARTIST:x\n{tags}"));
        assert_eq!((Some("Bradley Cooper"), Some("Lady Gaga")), (h.voice1.as_deref(), h.voice2.as_deref()), "{tags}");
    }
}

#[test]
fn usdb_video_tag_still_gives_the_youtube_id() {
    assert_eq!(Some("bo_efYhYU2A"), parse_header("#VIDEO:v=bo_efYhYU2A,co=x.jpg,p1=A,p2=B\n").youtube_id.as_deref());
}

#[test]
fn parse_song_reads_tags_and_draft_ignoring_case() {
    let text = "#TITLE:T\n#ARTIST:A\n#BPM:300\n#TAGS:draft, Christmas, Party\n: 0 4 5 La\nE\n";

    let song = parse_song("/x/a.txt", "a", text).unwrap();

    assert_eq!(Some("draft, Christmas, Party"), song.tags.as_deref());
    assert!(song.is_draft());
}

#[test]
fn is_draft_only_for_the_whole_draft_entry() {
    for tags in [None, Some("Christmas, Party"), Some("Drafty")] {
        assert!(!Song { tags: tags.map(str::to_owned), ..Song::default() }.is_draft(), "{tags:?}");
    }
}

/// Not in C#'s tests: what its number and tag reading refuses.
#[test]
fn only_plain_spaces_around_numbers_and_plain_letters_in_tags() {
    assert!(parse_notes(": 0 5 3\u{a0} la\nE\n").is_empty());
    assert_eq!(None, parse_header("#tıtle:x\n").title);
    assert_eq!(Some("x"), parse_header("#Title :x\n").title.as_deref());
}
