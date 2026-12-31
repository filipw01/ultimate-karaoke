//! The song's pictures below the window's page. Except for [`attach`], everything here is called on the main thread.

use std::cell::RefCell;

use tauri::{AppHandle, WebviewWindow};
use uk_app::playback::ScreenPass;
use uk_video_layer::{LayerStats, Rect, VideoLayer, VideoPicture};

use crate::sound::sound;

/// In the order they lie above each other.
const SOURCES: [VideoOf; 2] = [VideoOf::Preview, VideoOf::Game];

/// Which song's picture a hole of the page shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, specta::Type)]
pub enum VideoOf {
    Game,
    Preview,
}

/// In the order they have to go.
struct Pictures {
    holes: [(VideoOf, Option<ScreenPass>, VideoPicture); SOURCES.len()],
    _layer: VideoLayer,
}

thread_local! {
    /// The main thread's.
    static PICTURES: RefCell<Option<Pictures>> = const { RefCell::new(None) };
}

pub fn attach(app: &AppHandle, window: &WebviewWindow) {
    let (app, target) = (app.clone(), window.clone());
    let attached = window.with_webview(move |view| {
        let layer = match system_layer(&target, &view) {
            Ok(layer) => layer,
            Err(e) => return log::warn!("{e}"),
        };
        let holes = SOURCES.map(|source| {
            let picture = layer.picture();
            let pass = sound(&app).ok().map(|sound| match source {
                VideoOf::Game => sound.playback.show_on(picture.sink()),
                VideoOf::Preview => sound.playback.preview().show_on(picture.sink()),
            });
            (source, pass, picture)
        });
        #[cfg(windows)]
        if crate::option("--check").is_some() && crate::option("--check-part").as_deref() == Some(std::path::Path::new("smoke")) {
            for (_, _, picture) in &holes {
                picture.set_rect(Some(Rect { x: 0, y: 0, width: 16, height: 16 }));
                picture.sink().show(std::sync::Arc::new(TestFrame));
            }
        }
        PICTURES.set(Some(Pictures { holes, _layer: layer }));
    });
    if let Err(e) = attached {
        log::warn!("no video: {e}");
    }
}

#[cfg(target_os = "linux")]
fn system_layer(window: &WebviewWindow, view: &tauri::webview::PlatformWebview) -> Result<VideoLayer, String> {
    use gtk::prelude::*;
    let setting = crate::option("--video-layer").and_then(|name| name.to_str()?.parse().ok());
    let gtk_window = window.gtk_window().map_err(|e| e.to_string())?;
    VideoLayer::attach(&gtk_window, view.inner().upcast_ref(), setting).map_err(|e| e.to_string())
}

#[cfg(windows)]
fn system_layer(window: &WebviewWindow, _: &tauri::webview::PlatformWebview) -> Result<VideoLayer, String> {
    let handle = window.hwnd().map_err(|e| e.to_string())?;
    use tauri::Manager;
    let app = window.app_handle().clone();
    // SAFETY: with_webview supplies the live HWND and Tauri dispatches on the owning thread.
    unsafe {
        VideoLayer::attach(
            handle.0.cast(),
            std::sync::Arc::new(move |draw| {
                let _ = app.run_on_main_thread(draw);
            }),
        )
    }
    .map_err(|e| e.to_string())
}

#[cfg(target_os = "macos")]
fn system_layer(_: &WebviewWindow, view: &tauri::webview::PlatformWebview) -> Result<VideoLayer, String> {
    // SAFETY: with_webview supplies the live WKWebView on the main thread.
    unsafe { VideoLayer::attach(view.inner(), None) }.map_err(|e| e.to_string())
}

/// False: there is no video here.
pub fn set_hole(source: VideoOf, hole: Option<Rect>) -> bool {
    PICTURES.with_borrow(|pictures| {
        let Some(pictures) = pictures else { return false };
        for (_, _, picture) in pictures.holes.iter().filter(|(its, ..)| *its == source) {
            picture.set_rect(hole);
        }
        true
    })
}

pub fn stats() -> Vec<(VideoOf, LayerStats)> {
    PICTURES.with_borrow(|pictures| {
        pictures.iter().flat_map(|pictures| &pictures.holes).map(|(source, _, picture)| (*source, picture.stats())).collect()
    })
}

/// The app closes.
pub fn take_away() {
    PICTURES.take();
}

#[cfg(windows)]
struct TestFrame;

#[cfg(windows)]
impl uk_video_layer::Frame for TestFrame {
    fn size(&self) -> (usize, usize) {
        (2, 2)
    }
    fn stride(&self) -> usize {
        8
    }
    fn seq(&self) -> u64 {
        1
    }
    fn bytes(&self) -> &[u8] {
        &[0x40; 16]
    }
}
