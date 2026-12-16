//! One screen for the DJ and the singers: only Display 1 is used — in front, fullscreen, during a song — and it shows
//! every player assigned to either display. The saved assignment is never changed: with a second screen, Display 2's
//! players are back there.

use serde::{Deserialize, Serialize};

use super::{DisplayConfig, DisplayId};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SingleScreenMode {
    /// On while only one screen is connected.
    #[default]
    Automatic,
    On,
    Off,
}

pub fn is_active(mode: SingleScreenMode, screen_count: usize) -> bool {
    match mode {
        SingleScreenMode::On => true,
        SingleScreenMode::Off => false,
        SingleScreenMode::Automatic => screen_count <= 1,
    }
}

/// The players a display shows: as assigned, or (single-screen) all of them on Display 1, none on 2.
pub fn players_on(display: DisplayId, first: &DisplayConfig, second: &DisplayConfig, one_screen: bool) -> Vec<i32> {
    match (display, one_screen) {
        (DisplayId::Beamer1, false) => first.player_ids.clone(),
        (DisplayId::Beamer2, false) => second.player_ids.clone(),
        (DisplayId::Beamer1, true) => {
            let mut everyone = [first.player_ids.as_slice(), &second.player_ids].concat();
            everyone.sort_unstable();
            everyone.dedup();
            everyone
        }
        (DisplayId::Beamer2, true) => Vec::new(),
    }
}
