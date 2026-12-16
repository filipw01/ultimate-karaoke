use uk_core::game::phrase_rating::{popup_text, rate};

#[test]
fn rate_is_rounded_eighths() {
    for (perfection, rating) in [
        (1.00, 8),
        (0.94, 8), // USDX: "perfect!" already from ~94 %
        (0.93, 7),
        (0.82, 7),
        (0.80, 6),
        (0.69, 6),
        (0.68, 5),
        (0.00, 0),
        (1.20, 8), // clamped
    ] {
        assert_eq!(rating, rate(perfection), "{perfection}");
    }
}

#[test]
fn text_only_the_top_three() {
    for (rating, text) in [(8, Some("PERFECT!")), (7, Some("AWESOME!")), (6, Some("GREAT!")), (5, None), (0, None)] {
        assert_eq!(text, popup_text(rating).as_deref(), "{rating}");
    }
}
