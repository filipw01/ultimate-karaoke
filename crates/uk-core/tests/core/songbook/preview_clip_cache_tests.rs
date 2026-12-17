use chrono::{DateTime, TimeDelta, Utc};
use uk_core::songbook::preview_clip_cache::{CachedClip, file_name, to_delete};

const A_FILE: &str = "/songs/a.mp3|4000000|638000000000000000";

#[test]
fn file_name_same_media_and_start_same_file() {
    let name = file_name(A_FILE, 42.04);
    assert_eq!(name, file_name(A_FILE, 42.0));
    let hash = name.strip_suffix(".mp3").unwrap();
    assert!(hash.len() == 32 && hash.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')), "{name}");
}

#[test]
fn file_name_changed_file_or_other_start_new_file() {
    let name = file_name(A_FILE, 42.0);
    assert_ne!(name, file_name("/songs/a.mp3|4000001|638000000000000001", 42.0));
    assert_ne!(name, file_name(A_FILE, 42.1));
    assert_ne!(name, file_name("youtube:abc", 42.0));
}

fn clip(name: &str, bytes: u64, minutes: i64) -> CachedClip {
    let start: DateTime<Utc> = "2026-12-10T20:00:00Z".parse().unwrap();
    CachedClip { name: name.into(), bytes, last_used: start + TimeDelta::minutes(minutes) }
}

#[test]
fn to_delete_under_the_cap_nothing() {
    assert!(to_delete(&[clip("a.mp3", 300, 0), clip("b.mp3", 300, 1)], 600).is_empty());
}

#[test]
fn to_delete_over_the_cap_used_longest_ago_first_until_the_rest_fits() {
    let clips = [clip("new.mp3", 300, 120), clip("old.mp3", 300, 0), clip("mid.mp3", 300, 60), clip("older.mp3", 300, -5)];
    assert_eq!(["older.mp3", "old.mp3"], to_delete(&clips, 650)[..]);
}

#[test]
fn to_delete_the_newest_clip_stays_even_alone_over_the_cap() {
    assert_eq!(["a.mp3"], to_delete(&[clip("big.mp3", 900, 1), clip("a.mp3", 100, 0)], 500)[..]);
}
