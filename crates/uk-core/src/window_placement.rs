//! Finding the window's screen again.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WindowMode {
    #[default]
    Normal,
    Maximized,
    FullScreen,
}

/// A screen's working area in physical pixels, its scaling (pixels per logical pixel) and the name the OS gives it.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenArea {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub scaling: f64,
    pub name: Option<String>,
}

impl ScreenArea {
    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }
}

/// Where a window was when the app closed, so it opens there again: top-left in physical pixels (as the OS places
/// windows), size in logical pixels (the same on a Retina and a normal screen), and its mode. The size is the window's
/// normal size even when it was maximised, so un-maximising lands somewhere sensible. `screen` (name) and `screen_x` /
/// `screen_y` (its origin then) find a projector again after the monitor arrangement changed.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WindowPlacement {
    pub x: i32,
    pub y: i32,
    pub width: f64,
    pub height: f64,
    pub mode: WindowMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub screen: Option<String>,
    pub screen_x: i32,
    pub screen_y: i32,
}

impl WindowPlacement {
    /// Its screen is plugged in (found by name, or at its spot) — a display whose screen is unplugged is lost.
    pub fn is_connected(&self, screens: &[ScreenArea]) -> bool {
        self.fit(screens, 0.0, 0.0).is_some()
    }

    /// The placement adjusted to the screens connected now: on the screen that holds its top-left corner, shrunk to fit
    /// that screen (never below the minimum) and moved fully onto it. `None` when that screen is gone (an external monitor
    /// not plugged in today) — the window is then centred as on a first start.
    pub fn fit(&self, screens: &[ScreenArea], min_width: f64, min_height: f64) -> Option<Self> {
        // A little inside the corner: the title bar must be reachable to drag the window.
        let at_spot = |s: &&ScreenArea| s.contains(self.x + 20, self.y + 10);
        let named = |s: &&ScreenArea| self.screen.is_some() && s.name == self.screen;

        // 1. The named screen where it was; 2. the named screen moved elsewhere (arrangement changed): same offset on it;
        // 3. whatever screen is at the spot (no name saved, or another monitor plugged in there); else gone.
        let (screen, x, y) = if let Some(same) = screens.iter().find(|s| named(s) && at_spot(s)) {
            (same, self.x, self.y)
        } else if let Some(moved) = screens.iter().find(named) {
            (moved, self.x - self.screen_x + moved.x, self.y - self.screen_y + moved.y)
        } else {
            (screens.iter().find(at_spot)?, self.x, self.y)
        };

        let width = self.width.min(f64::from(screen.width) / screen.scaling).max(min_width);
        let height = self.height.min(f64::from(screen.height) / screen.scaling).max(min_height);
        let physical = |logical: f64| (logical * screen.scaling).round_ties_even() as i32;
        Some(Self {
            x: x.clamp(screen.x, (screen.x + screen.width - physical(width)).max(screen.x)),
            y: y.clamp(screen.y, (screen.y + screen.height - physical(height)).max(screen.y)),
            width,
            height,
            mode: self.mode,
            screen: screen.name.clone().or_else(|| self.screen.clone()),
            screen_x: screen.x,
            screen_y: screen.y,
        })
    }
}
