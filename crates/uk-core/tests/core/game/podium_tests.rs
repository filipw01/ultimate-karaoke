use uk_core::game::podium::{places, reveal_order};

#[test]
fn four_players_gold_silver_bronze_fourth_nothing() {
    assert_eq!(vec![2, 0, 1, 3], places(&[7000, 1200, 9100, 5000]));
}

#[test]
fn ties_share_a_place_and_the_next_skips() {
    assert_eq!(vec![1, 1, 3, 0], places(&[8000, 8000, 6000, 2000]));
}

#[test]
fn no_points_no_trophy() {
    assert_eq!(vec![1, 0, 0], places(&[4000, 0, 0]));
}

#[test]
fn one_player_gold() {
    assert_eq!(vec![1], places(&[3000]));
}

#[test]
fn reveal_order_bronze_first_gold_last() {
    assert_eq!(vec![3, 2, 1], reveal_order(&[1, 2, 3, 0]));
}

#[test]
fn reveal_order_only_places_that_exist() {
    assert_eq!(vec![3, 1], reveal_order(&[1, 1, 3]));
}
