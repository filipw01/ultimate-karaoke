//! yt-dlp versions are dates — "2026.08.19", hotfixes "2026.08.19.1". YouTube changes often and yt-dlp follows within
//! days, so an old version is the usual reason YouTube songs stop playing.

use chrono::{Datelike, NaiveDate};

use crate::casing::parse_digits;

/// Whether `latest` is newer than `current`; false when either is unreadable.
pub fn is_newer(latest: &str, current: &str) -> bool {
    let (Some(mut latest), Some(mut current)) = (parse(latest), parse(current)) else { return false };
    let length = latest.len().max(current.len());
    latest.resize(length, 0);
    current.resize(length, 0);
    latest > current
}

/// Days since the version was released ("2026.08.19" → its date), or `None` when unreadable.
pub fn age_in_days(version: &str, today: NaiveDate) -> Option<i64> {
    let [year, month @ 1..=12, day @ 1..=31, ..] = parse(version)?[..] else { return None };
    let first_of_month = NaiveDate::from_ymd_opt(year, month as u32, 1)?;
    let day = day.min(i32::from(first_of_month.num_days_in_month()));
    let released = first_of_month.checked_add_days(chrono::Days::new(day as u64 - 1))?;
    Some((today - released).num_days())
}

fn parse(version: &str) -> Option<Vec<i32>> {
    version.trim().trim_start_matches('v').split('.').map(parse_digits).collect()
}
