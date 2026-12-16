//! Gold, silver and bronze on the score screen. Places as in sports: equal scores share a place and the next one is
//! skipped (1, 1, 3). No points, no trophy.

use std::cmp::Reverse;

/// Bronze is the last trophy.
pub const LAST_PLACE: usize = 3;

/// Per score (same order): 1–3 for a trophy, 0 for none.
pub fn places(scores: &[i32]) -> Vec<usize> {
    let place = |score: i32| 1 + scores.iter().filter(|&&other| other > score).count();
    scores.iter().map(|&score| if score > 0 && place(score) <= LAST_PLACE { place(score) } else { 0 }).collect()
}

/// The places to reveal one after another, bronze first so gold comes last.
pub fn reveal_order(places: &[usize]) -> Vec<usize> {
    let mut order: Vec<usize> = places.iter().copied().filter(|&p| p > 0).collect();
    order.sort_by_key(|&p| Reverse(p));
    order.dedup();
    order
}
