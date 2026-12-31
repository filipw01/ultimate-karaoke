//! The song's video below a window's transparent web view.
//!
//! The page leaves a hole (a transparent area) and says where it is; the layer shows the picture there. The web view
//! keeps the mouse and the keyboard, and nothing of it is repainted for a new frame. A window can have several holes with
//! a picture of its own in each.
//!
//! ```text
//! main thread    VideoLayer::attach(window, web view, setting)   layer.picture()   picture.set_rect(hole)   drop
//! mpv's thread   picture.sink().show(frame)   clear()
//! ```
//!
//! | System | Layer | Otherwise |
//! |---|---|---|
//! | Linux, Wayland | [`LayerKind::Subsurface`] | [`LayerKind::Gl`] |
//! | Linux, X11 | [`LayerKind::Cairo`] | [`LayerKind::Gl`] |
//! | macOS | [`LayerKind::CoreAnimation`] | – |
//! | Windows | DirectComposition | WARP |
//!
//! Why these: `spikes/s1-video-layer/RESULT.md`.

use std::fmt;
use std::str::FromStr;
use std::sync::Arc;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::{VideoLayer, VideoPicture};

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod missing;
#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub use missing::{VideoLayer, VideoPicture};

#[cfg(any(windows, target_os = "macos"))]
mod native;
#[cfg(any(windows, target_os = "macos"))]
pub use native::{VideoLayer, VideoPicture};

/// One picture: 32 bits a pixel, blue first, the fourth byte unused, top row first. Nobody writes to it while an `Arc`
/// of it exists.
pub trait Frame: Send + Sync {
    /// Width and height in pixels.
    fn size(&self) -> (usize, usize);
    /// Bytes from one row to the next.
    fn stride(&self) -> usize;
    /// Another number for every picture.
    fn seq(&self) -> u64;
    fn bytes(&self) -> &[u8];
    /// The file the picture lies in, so that the compositor reads it without a copy.
    #[cfg(target_os = "linux")]
    fn shared_memory(&self) -> SharedMemory<'_>;
}

#[cfg(target_os = "linux")]
pub struct SharedMemory<'a> {
    pub file: std::os::fd::BorrowedFd<'a>,
    /// Of the whole file.
    pub len: usize,
    /// Where this picture starts.
    pub offset: usize,
}

/// A place inside the web view, in its logical (CSS) pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    /// The largest place in here with the proportions of a picture of this size, in the middle.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    fn fit(self, (width, height): (usize, usize)) -> Self {
        let (width, height) = (width.max(1) as f64, height.max(1) as f64);
        let scale = (f64::from(self.width) / width).min(f64::from(self.height) / height);
        // The odd pixel of rounding must not become a black line.
        let side = |length: f64, room: i32| {
            let length = (length * scale).round() as i32;
            if room - length <= 1 { room } else { length.max(1) }
        };
        let (width, height) = (side(width, self.width), side(height, self.height));
        Self { x: self.x + (self.width - width) / 2, y: self.y + (self.height - height) / 2, width, height }
    }

    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerKind {
    /// A surface of its own below the window's; the compositor scales and joins them. Wayland only.
    Subsurface,
    /// A widget that draws with the processor.
    Cairo,
    /// A widget that draws with OpenGL.
    Gl,
    #[cfg(target_os = "macos")]
    CoreAnimation,
    #[cfg(windows)]
    DirectComposition,
}

impl LayerKind {
    const NAMES: &[(Self, &str)] = &[
        #[cfg(target_os = "macos")]
        (Self::CoreAnimation, "core-animation"),
        #[cfg(windows)]
        (Self::DirectComposition, "direct-composition"),
        (Self::Subsurface, "subsurface"), (Self::Cairo, "cairo"), (Self::Gl, "gl")];
}

impl fmt::Display for LayerKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(Self::NAMES.iter().find(|(kind, _)| kind == self).map_or("", |(_, name)| name))
    }
}

/// For the setting; anything else (`auto`) is no choice.
impl FromStr for LayerKind {
    type Err = ();

    fn from_str(name: &str) -> Result<Self, ()> {
        Self::NAMES.iter().find(|(_, known)| *known == name).map(|(kind, _)| *kind).ok_or(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerError(pub String);

impl fmt::Display for LayerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "no video layer: {}", self.0)
    }
}

impl std::error::Error for LayerError {}

/// Where the frames go in, from any thread. Clones are the same picture; after the [`VideoPicture`] or the
/// [`VideoLayer`] is gone they do nothing.
#[derive(Clone)]
pub struct VideoSink(Arc<dyn Target>);

impl VideoSink {
    pub fn show(&self, frame: Arc<dyn Frame>) {
        self.0.show(frame);
    }

    /// Takes the last picture away (another song, or none): black until the next one.
    pub fn clear(&self) {
        self.0.clear();
    }
}

trait Target: Send + Sync {
    fn show(&self, frame: Arc<dyn Frame>);
    fn clear(&self);
}

/// What became of the pictures so far.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LayerStats {
    pub received: u64,
    /// On the screen, as far as the layer is told.
    pub shown: u64,
    /// Replaced by a newer one before the screen took them.
    pub discarded: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_keeps_its_proportions() {
        let hole = Rect { x: 10, y: 20, width: 1920, height: 1080 };
        assert_eq!(hole.fit((1280, 720)), hole);
        assert_eq!(hole.fit((640, 480)), Rect { x: 250, y: 20, width: 1440, height: 1080 });
        assert_eq!(hole.fit((1920, 800)), Rect { x: 10, y: 160, width: 1920, height: 800 });
        // 854×480 is not quite 16:9
        assert_eq!(hole.fit((854, 480)), hole);
        assert_eq!(Rect { width: 3, height: 900, ..hole }.fit((1920, 1080)), Rect { x: 10, y: 469, width: 3, height: 2 });
    }

    #[test]
    fn the_setting_reads_what_it_wrote() {
        for &(kind, name) in LayerKind::NAMES {
            assert_eq!(kind.to_string(), name);
            assert_eq!(name.parse(), Ok(kind));
        }
        assert_eq!("auto".parse::<LayerKind>(), Err(()));
    }
}
