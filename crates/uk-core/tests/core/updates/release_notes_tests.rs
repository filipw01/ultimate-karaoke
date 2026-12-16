use uk_core::updates::release_note_lines;

#[test]
fn bullets_become_plain_lines() {
    let md = "## What's new\n\n- **Queue** kept over a restart\r\n* Fewer `YouTube` lookups\n\nPlain sentence.\n";

    assert_eq!(vec!["Queue kept over a restart", "Fewer YouTube lookups", "Plain sentence."], release_note_lines(md));
}

#[test]
fn no_notes_no_lines() {
    assert!(release_note_lines("").is_empty());
    assert!(release_note_lines("\n  \n# Title\n- \nhttps://github.com/x/releases").is_empty());
}
