//! The singer screens: who is shown where, single-screen mode, and finding a window's screen again.

mod display_config;
pub mod single_screen;
mod window_placement;

pub use display_config::{DisplayConfig, DisplayId};
pub use single_screen::SingleScreenMode;
pub use window_placement::{ScreenArea, WindowMode, WindowPlacement};
