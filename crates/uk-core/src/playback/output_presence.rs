//! Whether a channel's chosen output is plugged in, and what replaces one that is gone: the speaker the system plays on
//! now, chosen for good. Not "System default": the OS makes a returning Bluetooth speaker its default again, and the
//! game went back to it by itself. When it is back the host is told and chooses it again.

use std::collections::HashSet;

/// mpv's id of the system default output (always there).
pub const SYSTEM_DEFAULT: &str = "auto";

pub fn is_missing(chosen: &str, present: &HashSet<String>) -> bool {
    chosen != SYSTEM_DEFAULT && !present.contains(chosen)
}

/// - `lost`: the output that is gone.
/// - `present`: outputs plugged in now.
/// - `system_defaults`: the system's default output as different sources report it, best first (`None` = unknown).
pub fn replacement<'a>(
    lost: &str,
    present: &HashSet<String>,
    system_defaults: impl IntoIterator<Item = Option<&'a str>>,
) -> &'a str {
    system_defaults.into_iter().flatten().find(|&id| id != lost && present.contains(id)).unwrap_or(SYSTEM_DEFAULT)
}
