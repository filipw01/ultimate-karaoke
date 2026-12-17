use chrono::{DateTime, TimeDelta, Utc};
use uk_core::songbook::LookupAllowance;

fn at(sec: i64) -> DateTime<Utc> {
    "2026-12-10T20:00:00Z".parse::<DateTime<Utc>>().unwrap() + TimeDelta::seconds(sec)
}

fn allowance(burst: u32) -> LookupAllowance {
    LookupAllowance::new(burst, TimeDelta::minutes(2))
}

#[test]
fn try_take_a_burst_then_no_more() {
    let mut allowance = allowance(3);
    assert!(allowance.try_take(at(0)));
    assert!(allowance.try_take(at(0)));
    assert!(allowance.try_take(at(1)));
    assert!(!allowance.try_take(at(2)));
}

#[test]
fn try_take_one_more_after_each_interval() {
    let mut allowance = allowance(1);
    assert!(allowance.try_take(at(0)));
    assert!(!allowance.try_take(at(119)));
    assert!(allowance.try_take(at(121)));
    assert!(!allowance.try_take(at(122)));
}

#[test]
fn try_take_a_long_quiet_time_earns_no_more_than_the_burst() {
    let mut allowance = allowance(2);
    assert!(allowance.try_take(at(0)));
    let later = at(5 * 3600);
    assert!(allowance.try_take(later));
    assert!(allowance.try_take(later));
    assert!(!allowance.try_take(later));
}

#[test]
fn try_take_clock_set_back_earns_nothing() {
    let mut allowance = allowance(1);
    assert!(allowance.try_take(at(0)));
    assert!(!allowance.try_take(at(-3600)));
    assert!(!allowance.try_take(at(60)));
    assert!(allowance.try_take(at(120)));
}
