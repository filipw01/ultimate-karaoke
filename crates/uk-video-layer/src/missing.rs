use std::convert::Infallible;

use crate::{LayerError, LayerKind, LayerStats, Rect, VideoSink};

/// Windows and macOS: not written yet. `README.md` says what belongs here. It cannot be made, so the app runs without a
/// picture and says so.
pub struct VideoLayer(Infallible);

impl VideoLayer {
    /// `web_view`: the window's `HWND` on Windows, the `WKWebView` on macOS.
    pub fn attach(_web_view: *mut std::ffi::c_void, _setting: Option<LayerKind>) -> Result<Self, LayerError> {
        Err(LayerError(format!("not written for {} yet", std::env::consts::OS)))
    }

    pub fn kind(&self) -> LayerKind {
        match self.0 {}
    }

    pub fn picture(&self) -> VideoPicture {
        match self.0 {}
    }
}

pub struct VideoPicture(Infallible);

impl VideoPicture {
    pub fn sink(&self) -> VideoSink {
        match self.0 {}
    }

    pub fn set_rect(&self, _hole: Option<Rect>) {
        match self.0 {}
    }

    pub fn stats(&self) -> LayerStats {
        match self.0 {}
    }
}
