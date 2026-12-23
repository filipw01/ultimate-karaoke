//! Song folders on USB drives come and go. Between two checks: which sources disappeared (toast, songs greyed) and
//! which came back (toast, rescan). Only enabled sources count — a switched-off source is nobody's concern.

use std::collections::HashSet;

use crate::localization::text;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvailabilityChange {
    pub went_away: Vec<String>,
    pub came_back: Vec<String>,
}

pub fn diff(unavailable_before: &HashSet<String>, unavailable_now: &HashSet<String>) -> AvailabilityChange {
    AvailabilityChange {
        went_away: sorted(unavailable_now.difference(unavailable_before)),
        came_back: sorted(unavailable_before.difference(unavailable_now)),
    }
}

fn sorted<'a>(ids: impl Iterator<Item = &'a String>) -> Vec<String> {
    let mut ids: Vec<String> = ids.cloned().collect();
    ids.sort();
    ids
}

/// What the host is told when a song from an unreachable folder cannot be loaded.
pub fn not_connected(source_label: &str) -> String {
    text::format("source.not_connected", "{0} is not connected — plug in the drive.", &[source_label.into()])
}
