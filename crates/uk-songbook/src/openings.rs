//! Not from C#: what the log says about an opened page. The phone tells once whether it has the songs, how long that took,
//! how often it had to ask and whether it still had the list from before. Silence is told too: such a load never finished.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::Duration;

use serde::Deserialize;

/// A page that has told nothing for so long has not finished loading, or was closed.
pub(crate) const SILENT_AFTER: Duration = Duration::from_secs(25);

/// Where the phone has the list of songs from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum From {
    /// It kept the list of an earlier visit, and nothing has changed since.
    Kept,
    Sent,
    /// The phone's browser does not tell.
    Unknown,
    /// It gave up; the page asks again with its next look at the TV.
    Nowhere,
    /// The page was closed before the songs were there.
    Left,
}

/// What the phone tells, once per opened page.
#[derive(Debug, Clone, Copy, Deserialize)]
pub(crate) struct Told {
    pub ms: u32,
    /// Requests for the list, the first one included.
    pub tries: u32,
    pub from: From,
}

impl Told {
    pub fn line(self) -> String {
        let Self { ms, tries, from } = self;
        let line = match from {
            From::Kept => format!("had the songs {ms} ms after opening the songbook, kept from an earlier visit"),
            From::Sent => format!("had the songs {ms} ms after opening the songbook, sent now"),
            From::Unknown => format!("had the songs {ms} ms after opening the songbook"),
            From::Nowhere => format!("got no songs in {ms} ms after opening the songbook"),
            From::Left => format!("closed the songbook after {ms} ms, before the songs were there"),
        };
        if tries > 1 { format!("{line}; asked {tries} times") } else { line }
    }
}

/// The opened pages that have told nothing yet, by the phone's address.
#[derive(Default)]
pub(crate) struct Openings(Mutex<(u64, HashMap<IpAddr, u64>)>);

impl Openings {
    /// The opening's number, and whether the one before it from there has told nothing.
    pub fn opened(&self, phone: IpAddr) -> (u64, bool) {
        let (last, silent) = &mut *self.0.lock().unwrap();
        *last += 1;
        (*last, silent.insert(phone, *last).is_some())
    }

    pub fn told(&self, phone: IpAddr) {
        self.0.lock().unwrap().1.remove(&phone);
    }

    /// Whether this opening has told nothing until now; asked once, at [`SILENT_AFTER`].
    pub fn still_silent(&self, phone: IpAddr, opening: u64) -> bool {
        let silent = &mut self.0.lock().unwrap().1;
        let is_silent = silent.get(&phone) == Some(&opening);
        if is_silent {
            silent.remove(&phone);
        }
        is_silent
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_list_a_sent_one_and_a_load_without_songs_read_differently() {
        let line = |ms, tries, from| Told { ms, tries, from }.line();
        assert_eq!("had the songs 74 ms after opening the songbook, kept from an earlier visit", line(74, 1, From::Kept));
        assert_eq!("had the songs 2310 ms after opening the songbook, sent now; asked 2 times", line(2310, 2, From::Sent));
        assert_eq!("got no songs in 16020 ms after opening the songbook; asked 4 times", line(16020, 4, From::Nowhere));
        assert_eq!("closed the songbook after 900 ms, before the songs were there", line(900, 1, From::Left));
    }

    #[test]
    fn only_an_opening_that_told_nothing_is_silent_and_only_once() {
        let (openings, one, two) = (Openings::default(), IpAddr::from([10, 0, 0, 1]), IpAddr::from([10, 0, 0, 2]));
        let (first, _) = openings.opened(one);
        let (other, before) = openings.opened(two);
        assert!(!before);
        openings.told(two);
        assert!(!openings.still_silent(two, other));

        let (second, before) = openings.opened(one);
        assert!(before, "the first told nothing before the page was opened again");
        assert!(!openings.still_silent(one, first), "said when it was opened again");
        assert!(openings.still_silent(one, second));
        assert!(!openings.still_silent(one, second));
    }
}
