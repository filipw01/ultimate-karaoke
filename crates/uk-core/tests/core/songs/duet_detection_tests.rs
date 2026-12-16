use uk_core::songs::UsdbCatalogEntry;
use uk_core::songs::ultrastar_parser::parse_song;

fn is_duet(body: &str) -> bool {
    let text = format!("#TITLE:Shallow\n#ARTIST:Bradley Cooper & Lady Gaga\n#BPM:300\n{body}");
    parse_song("/x/a.txt", "a", &text).unwrap().is_duet
}

#[test]
fn local_file_with_a_second_voice_is_a_duet() {
    for body in [
        "P1\n: 0 4 5 Tell\nP2\n: 20 4 5 Tell\nE\n",           // newer files
        "P 1\n: 0 4 5 Tell\nP 2\n: 20 4 5 Tell\nE\n",         // older files
        "P1\r\n: 0 4 5 Tell\r\nP2\r\n: 20 4 5 Tell\r\nE\r\n", // Windows line ends
    ] {
        assert!(is_duet(body), "{body:?}");
    }
}

#[test]
fn local_file_one_voice_is_not() {
    assert!(!is_duet(": 0 4 5 Tell\n: 4 4 5 me\nE\n"));
}

#[test]
fn local_file_only_p1_is_not() {
    // Some solo files carry a lone "P1" marker.
    assert!(!is_duet("P1\n: 0 4 5 Tell\nE\n"));
}

#[test]
fn local_file_lyrics_saying_p2_is_not() {
    // A syllable "P2" is part of a note line, never a line of its own.
    assert!(!is_duet(": 0 4 5 P2\nE\n"));
}

#[test]
fn usdb_song_marked_duet_in_the_title() {
    for (title, duet) in [
        ("Shallow [DUET]", true),
        ("A Whole New World (Album Version) [duet]", true),
        ("Shallow", false),
        ("Duet for one", false),
    ] {
        let entry = UsdbCatalogEntry { song_id: 1, title: title.into(), artist: "A".into(), ..Default::default() };
        assert_eq!(duet, entry.to_song().is_duet, "{title}");
    }
}
