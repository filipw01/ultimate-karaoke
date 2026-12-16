//! The word a player gets at the end of each phrase, after UltraStar Deluxe (`Rating := Round(LinePerfection * 8)`).
//! USDX shows all nine levels (awful … perfect); we show only the top three so the beamer praises and never mocks.

use crate::localization::text;

pub const MAX_RATING: i32 = 8;

/// 0..8 from the share of the phrase's points sung (0..1). Banker's rounding like Pascal's Round.
pub fn rate(perfection: f64) -> i32 {
    (perfection.clamp(0.0, 1.0) * f64::from(MAX_RATING)).round_ties_even() as i32
}

/// The popup text, or `None` for ratings that show nothing (below "great").
pub fn popup_text(rating: i32) -> Option<String> {
    match rating {
        8 => Some(text::get("rating.perfect", "PERFECT!")),
        7 => Some(text::get("rating.awesome", "AWESOME!")),
        6 => Some(text::get("rating.great", "GREAT!")),
        _ => None,
    }
}
