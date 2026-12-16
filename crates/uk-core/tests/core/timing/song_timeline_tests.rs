use crate::assert_close;
use uk_core::songs::Song;
use uk_core::timing::SongTimeline;

/// #BPM 75 (UltraStar beats are quarter beats: 60 / (75 × 4) = 0.2 s per beat). The last note ends at beat 500 → 100 s +
/// gap.
fn song() -> Song {
    Song { bpm: 75.0, ..Song::default() }
}

fn timeline(song: Song, media_length_sec: Option<f64>) -> SongTimeline {
    const LAST_BEAT: i32 = 500;
    const TAIL_SEC: f64 = 4.0;
    SongTimeline::new(&song, LAST_BEAT, TAIL_SEC, media_length_sec)
}

#[test]
fn length_unknown_ends_tail_after_last_note() {
    let t = timeline(song(), None);

    assert_close(0.0, t.start_sec, 3);
    assert_close(104.0, t.end_sec, 3);
}

#[test]
fn gap_shifts_the_last_note() {
    assert_close(116.0, timeline(Song { gap_ms: 12000.0, ..song() }, None).end_sec, 3);
}

#[test]
fn start_elapsed_counts_from_start_not_from_zero() {
    let t = timeline(Song { start_sec: Some(30.0), ..song() }, None);

    assert_close(0.0, t.elapsed_sec(30.0), 3);
    assert_close(10.0, t.elapsed_sec(40.0), 3);
    assert_close(74.0, t.length_sec(), 3);
}

#[test]
fn end_before_last_note_wins() {
    assert_close(80.0, timeline(Song { end_ms: Some(80000.0), ..song() }, None).end_sec, 3);
}

#[test]
fn shorter_media_wins() {
    // e.g. a YouTube-only song: video 160 s, #VIDEOGAP 70 s → 90 s of game time (the caller subtracts the gap).
    assert_close(90.0, timeline(song(), Some(90.0)).end_sec, 3);
}

#[test]
fn longer_media_plays_to_its_end() {
    // The outro after the last note belongs to the song (a 3:31 video whose last note ends at 3:06).
    assert_close(211.0, timeline(song(), Some(211.0)).end_sec, 3);
}

#[test]
fn end_after_last_note_wins() {
    assert_close(150.0, timeline(Song { end_ms: Some(150000.0), ..song() }, Some(211.0)).end_sec, 3);
}

#[test]
fn end_with_unknown_length_wins() {
    assert_close(150.0, timeline(Song { end_ms: Some(150000.0), ..song() }, None).end_sec, 3);
}

#[test]
fn end_after_the_media_stops_with_the_media() {
    assert_close(120.0, timeline(Song { end_ms: Some(150000.0), ..song() }, Some(120.0)).end_sec, 3);
}

#[test]
fn remaining_and_fraction() {
    let t = timeline(Song { start_sec: Some(4.0), ..song() }, None); // 4 … 104

    assert_close(50.0, t.remaining_sec(54.0), 3);
    assert_close(0.5, t.fraction(54.0), 3);
    assert_close(0.0, t.fraction(0.0), 3); // before the start: clamped
    assert_close(1.0, t.fraction(200.0), 3); // after the end: clamped
    assert_close(0.0, t.remaining_sec(200.0), 3);
}

#[test]
fn end_before_start_is_empty_not_negative() {
    let t = timeline(Song { start_sec: Some(50.0), end_ms: Some(20000.0), ..song() }, None);

    assert_close(0.0, t.length_sec(), 3);
    assert_close(0.0, t.fraction(60.0), 3);
}
