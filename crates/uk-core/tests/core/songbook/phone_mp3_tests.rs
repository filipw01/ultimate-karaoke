use uk_core::songbook::ByteRange;
use uk_core::songbook::phone_mp3::{at, length};

#[test]
fn length_whole_frames() {
    for (sec, expected) in [(0.0, 0), (0.024, 384), (0.025, 768), (236.04, 3_776_640)] {
        assert_eq!(expected, length(sec), "{sec}");
    }
}

#[test]
fn at_the_frames_time_and_what_to_leave_out() {
    assert_eq!((0.0, 0), at(0));
    assert_eq!((0.0, 383), at(383));
    let (start_sec, skip) = at(1_920_010); // 16 000 bytes a second
    assert!((start_sec - 120.0).abs() < 1e-6);
    assert_eq!(10, skip);
}

#[test]
fn range_parse() {
    for (header, from, to, is_partial) in [
        (None, 0, 999, false),
        (Some("bytes=0-1"), 0, 1, true),
        (Some("bytes=0-"), 0, 999, true),
        (Some("bytes=800-"), 800, 999, true),
        (Some("Bytes=800-5000"), 800, 999, true),
        (Some("bytes=-100"), 900, 999, true),
        (Some("bytes=-5000"), 0, 999, true),
        (Some("bytes=0-1,5-6"), 0, 999, false),
        (Some("bytes=5-2"), 0, 999, false),
        (Some("bytes=-"), 0, 999, false),
        (Some("bytes=a-b"), 0, 999, false),
        (Some("seconds=1-2"), 0, 999, false),
    ] {
        let expected = ByteRange { from, end: to + 1, is_partial };
        assert_eq!(Some(expected), ByteRange::parse(header, 1000), "{header:?}");
    }
}

#[test]
fn range_outside_the_file() {
    for header in ["bytes=1000-", "bytes=5000-6000", "bytes=-0"] {
        assert_eq!(None, ByteRange::parse(Some(header), 1000), "{header}");
    }
}
