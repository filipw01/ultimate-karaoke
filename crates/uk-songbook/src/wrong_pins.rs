//! How often a phone may be wrong about the PIN. Four digits are quickly tried by a program, so after a few wrong ones its
//! address has to wait, longer each time: all 10,000 take one address more than 200 days. Only in memory.

use std::collections::hash_map::RandomState;
use std::collections::{HashMap, HashSet};
use std::hash::BuildHasher;
use std::net::IpAddr;
use std::time::{Duration, Instant};

/// So many different wrong PINs cost nothing.
const FREE: usize = 4;
/// After the next one. It doubles with each further one, up to [`LONGEST_WAIT`].
const FIRST_WAIT: Duration = Duration::from_secs(30);
const LONGEST_WAIT: Duration = Duration::from_secs(30 * 60);
/// Since the last new wrong one. Shorter, and it would pay to pause instead of waiting.
const FORGOTTEN_AFTER: Duration = Duration::from_secs(6 * 60 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PinCheck {
    Right,
    /// Or none was sent.
    Wrong,
    /// Nothing from this address is looked at until then, not even the right one: that would tell which it is.
    Wait(Duration),
}

#[derive(Debug, Default)]
pub(crate) struct WrongPins {
    /// By address and not by the page's own id, which a program would change.
    phones: HashMap<IpAddr, Phone>,
    hasher: RandomState,
}

#[derive(Debug)]
struct Phone {
    /// Hashes of the wrong ones. An open page asks every few seconds with the PIN it has, so the same one again is no new try.
    tried: HashSet<u64>,
    last_at: Instant,
    waits_until: Instant,
}

impl WrongPins {
    pub fn check(&mut self, address: IpAddr, sent: Option<&str>, pin: &str, now: Instant) -> PinCheck {
        self.phones.retain(|_, phone| now.saturating_duration_since(phone.last_at) < FORGOTTEN_AFTER);
        let left = self.phones.get(&address).map(|phone| phone.waits_until.saturating_duration_since(now));
        if let Some(left) = left.filter(|left| !left.is_zero()) {
            return PinCheck::Wait(left);
        }

        let Some(sent) = sent.map(str::trim).filter(|sent| !sent.is_empty()) else { return PinCheck::Wrong };
        if sent == pin {
            self.phones.remove(&address);
            return PinCheck::Right;
        }

        let new = || Phone { tried: HashSet::new(), last_at: now, waits_until: now };
        let phone = self.phones.entry(address).or_insert_with(new);
        if !phone.tried.insert(self.hasher.hash_one(sent)) {
            return PinCheck::Wrong;
        }

        phone.last_at = now;
        let Some(doublings) = phone.tried.len().checked_sub(FREE + 1) else { return PinCheck::Wrong };
        let wait = FIRST_WAIT.saturating_mul(1 << doublings.min(10)).min(LONGEST_WAIT);
        phone.waits_until = now + wait;
        log::info!("A phone has sent {} wrong PINs and waits {} s", phone.tried.len(), wait.as_secs());
        PinCheck::Wait(wait)
    }

    /// The PIN is another one.
    pub fn forget(&mut self) {
        self.phones.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIN: &str = "1234";
    const PHONE: IpAddr = IpAddr::V4(std::net::Ipv4Addr::new(192, 168, 1, 7));
    const OTHER: IpAddr = IpAddr::V4(std::net::Ipv4Addr::new(192, 168, 1, 8));

    /// With a clock the test moves.
    struct Door {
        pins: WrongPins,
        now: Instant,
    }

    impl Door {
        fn new() -> Self {
            Self { pins: WrongPins::default(), now: Instant::now() }
        }

        fn sends(&mut self, address: IpAddr, pin: &str) -> PinCheck {
            self.pins.check(address, Some(pin), PIN, self.now)
        }

        fn passes(&mut self, sec: u64) {
            self.now += Duration::from_secs(sec);
        }
    }

    fn wait(sec: u64) -> PinCheck {
        PinCheck::Wait(Duration::from_secs(sec))
    }

    #[test]
    fn four_wrong_ones_are_free_then_each_waits_twice_as_long_up_to_half_an_hour() {
        let mut door = Door::new();
        for guess in 0..4 {
            assert_eq!(PinCheck::Wrong, door.sends(PHONE, &format!("{guess:04}")));
        }
        for (guess, sec) in (4..).zip([30, 60, 120, 240, 480, 960, 1800, 1800, 1800]) {
            assert_eq!(wait(sec), door.sends(PHONE, &format!("{guess:04}")));
            door.passes(sec);
        }
    }

    #[test]
    fn while_it_waits_even_the_right_one_is_not_looked_at_and_then_it_is() {
        let mut door = Door::new();
        (0..5).for_each(|guess| _ = door.sends(PHONE, &format!("{guess:04}")));

        door.passes(20);
        assert_eq!(wait(10), door.sends(PHONE, PIN));
        assert_eq!(wait(10), door.sends(PHONE, "0009"), "asking meanwhile makes it no longer");
        assert_eq!(wait(10), door.pins.check(PHONE, None, PIN, door.now));
        door.passes(10);
        assert_eq!(PinCheck::Right, door.sends(PHONE, PIN));

        // Right once, it begins anew.
        (0..4).for_each(|guess| assert_eq!(PinCheck::Wrong, door.sends(PHONE, &format!("{guess:04}"))));
    }

    #[test]
    fn another_phone_is_not_held_up() {
        let mut door = Door::new();
        (0..5).for_each(|guess| _ = door.sends(PHONE, &format!("{guess:04}")));

        assert_eq!(PinCheck::Wrong, door.sends(OTHER, "0000"));
        assert_eq!(PinCheck::Right, door.sends(OTHER, PIN));
        assert_eq!(wait(30), door.sends(PHONE, PIN), "and does not help the first");
    }

    /// Both pages of one phone ask on and on with the PINs they have.
    #[test]
    fn the_same_wrong_one_again_and_none_at_all_are_no_tries() {
        let mut door = Door::new();
        for _ in 0..1000 {
            for pin in ["0000", "0001", " 0001 ", "", " "] {
                assert_eq!(PinCheck::Wrong, door.sends(PHONE, pin));
            }
            assert_eq!(PinCheck::Wrong, door.pins.check(PHONE, None, PIN, door.now));
            door.passes(2);
        }
    }

    #[test]
    fn it_is_forgotten_after_an_evening_or_with_a_new_pin() {
        let mut door = Door::new();
        (0..5).for_each(|guess| _ = door.sends(PHONE, &format!("{guess:04}")));
        door.passes(6 * 3600);
        assert_eq!(PinCheck::Wrong, door.sends(PHONE, "0005"));
        assert_eq!(1, door.pins.phones[&PHONE].tried.len());

        (0..5).for_each(|guess| _ = door.sends(PHONE, &format!("{guess:04}")));
        door.pins.forget();
        assert_eq!(PinCheck::Right, door.sends(PHONE, PIN));
        assert!(door.pins.phones.is_empty());
    }

    /// As fast as it is let, and also with pauses until everything is forgotten.
    #[test]
    fn trying_all_takes_one_address_months() {
        const DAY: u64 = 24 * 3600;
        for tries_before_a_pause in [4, 5, 10, 11, usize::MAX] {
            let mut door = Door::new();
            let began = door.now;
            for guess in 0..10_000 {
                if let PinCheck::Wait(wait) = door.sends(PHONE, &format!("x{guess}")) {
                    door.now += wait;
                }
                if (guess + 1) % tries_before_a_pause == 0 {
                    door.passes(FORGOTTEN_AFTER.as_secs());
                }
            }
            let days = (door.now - began).as_secs() / DAY;
            assert!(days > 200, "{days} days with a pause after {tries_before_a_pause}");
        }
    }
}
