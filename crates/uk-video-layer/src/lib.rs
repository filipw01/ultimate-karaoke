//! The song's video below a window's transparent web view.
//!
//! The page leaves a hole (a transparent area) and says where it is; the layer shows the picture there. The web view
//! keeps the mouse and the keyboard, and nothing of it is repainted for a new frame.
//!
//! ```text
//! main thread    VideoLayer::attach(window, web view, setting)   set_rect(hole)   drop
//! mpv's thread   layer.sink().show(frame)   clear()
//! ```
//!
//! | System | Layer | Otherwise |
//! |---|---|---|
//! | Linux, Wayland | [`LayerKind::Subsurface`] | [`LayerKind::Gl`] |
//! | Linux, X11 | [`LayerKind::Cairo`] | [`LayerKind::Gl`] |
//! | Windows, macOS | not written yet, see `README.md` | – |
//!
//! Why these: `spikes/s1-video-layer/RESULT.md`.

use std::fmt;
use std::str::FromStr;
use std::sync::Arc;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::VideoLayer;

#[cfg(not(target_os = "linux"))]
mod missing;
#[cfg(not(target_os = "linux"))]
pub use missing::VideoLayer;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerKind {
    /// A surface of its own below the window's; the compositor scales and joins them. Wayland only.
    Subsurface,
    /// A widget that draws with the processor.
    Cairo,
    /// A widget that draws with OpenGL.
    Gl,
}

impl LayerKind {
    const NAMES: [(Self, &str); 3] = [(Self::Subsurface, "subsurface"), (Self::Cairo, "cairo"), (Self::Gl, "gl")];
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

/// Where the pictures go in, from any thread. Clones are the same layer; after the [`VideoLayer`] is gone they do
/// nothing.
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
    fn the_setting_reads_what_it_wrote() {
        for (kind, name) in LayerKind::NAMES {
            assert_eq!(kind.to_string(), name);
            assert_eq!(name.parse(), Ok(kind));
        }
        assert_eq!("auto".parse::<LayerKind>(), Err(()));
    }
}
