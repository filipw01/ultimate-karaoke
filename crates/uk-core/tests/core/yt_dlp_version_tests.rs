use chrono::NaiveDate;
use uk_core::yt_dlp_version::{age_in_days, is_newer};

#[test]
fn is_newer_compares_date_versions() {
    for (latest, current, newer) in [
        ("2026.10.05", "2026.08.19", true),
        ("2026.08.19.1", "2026.08.19", true), // hotfix
        ("2026.08.19", "2026.08.19", false),
        ("2026.08.19", "2026.10.05", false),
        ("2027.01.02", "2026.12.30", true),
        ("", "2026.08.19", false), // unknown (null in C#)
        ("nightly", "2026.08.19", false),
    ] {
        assert_eq!(newer, is_newer(latest, current), "{latest} / {current}");
    }
}

#[test]
fn age_in_days_from_the_version_date() {
    let today = NaiveDate::from_ymd_opt(2026, 10, 7).unwrap();
    assert_eq!(Some(49), age_in_days("2026.08.19", today));
    assert_eq!(None, age_in_days("garbage", today));
}
