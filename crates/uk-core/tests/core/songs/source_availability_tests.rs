use crate::set;
use uk_core::songs::source_availability::diff;

#[test]
fn diff_reports_what_went_away_and_what_came_back() {
    let change = diff(&set(&["a", "b"]), &set(&["b", "c"]));

    assert_eq!(vec!["c"], change.went_away);
    assert_eq!(vec!["a"], change.came_back);
}

#[test]
fn diff_no_change_nothing() {
    let change = diff(&set(&["a"]), &set(&["a"]));

    assert!(change.went_away.is_empty());
    assert!(change.came_back.is_empty());
}

#[test]
fn diff_at_start_everything_missing_went_away() {
    assert_eq!(vec!["x"], diff(&set(&[]), &set(&["x"])).went_away);
}
