//! `--check <folder>`: the app drives itself through its screens, writes what it measured and pictures of the window to
//! the folder, and closes. The page's side is `src/check.ts`. Without the option these commands do nothing.

use std::path::PathBuf;

use tauri::{AppHandle, Manager, State, WebviewWindow};

pub struct Check {
    pub folder: Option<PathBuf>,
    /// `--check-part <name>`: what to go through; without it the library.
    pub part: Option<String>,
}

impl Check {
    pub fn is_on(&self) -> bool {
        self.folder.is_some()
    }

    fn path(&self, name: &str, ending: &str) -> Option<PathBuf> {
        let safe: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
        Some(self.folder.as_ref()?.join(format!("{safe}.{ending}")))
    }
}

#[tauri::command]
pub fn check_report(check: State<Check>, name: String, json: String) -> Result<(), String> {
    let Some(path) = check.path(&name, "json") else { return Ok(()) };
    println!("[check] {}", path.display());
    std::fs::write(path, json).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn check_finish(app: AppHandle, check: State<Check>, failed: bool) {
    if check.is_on() {
        app.exit(i32::from(failed));
    }
}

/// As if somebody closed the window.
#[tauri::command]
pub fn check_close(window: WebviewWindow, check: State<Check>) -> Result<(), String> {
    if check.is_on() { window.close().map_err(|e| e.to_string()) } else { Ok(()) }
}

/// As if somebody began or ended a song: nothing in the app says so yet.
#[tauri::command]
pub async fn check_singing(app: AppHandle, on: bool) -> Result<(), String> {
    if app.state::<Check>().is_on() {
        crate::commands::away(app, move |app, desktop| desktop.engine.set_singing(app, on)).await?;
    }
    Ok(())
}

/// A picture of the page as it is now. Answers when the file is written.
#[tauri::command]
pub async fn check_picture(window: WebviewWindow, check: State<'_, Check>, name: String) -> Result<(), String> {
    let Some(path) = check.path(&name, "png") else { return Ok(()) };
    picture(&window, path)
}

#[cfg(target_os = "linux")]
fn picture(window: &WebviewWindow, path: PathBuf) -> Result<(), String> {
    use webkit2gtk::{SnapshotOptions, SnapshotRegion, WebViewExt};

    let (done, wait) = std::sync::mpsc::channel();
    let take = move |webview: tauri::webview::PlatformWebview| {
        let write = move |surface: cairo::Surface| -> Result<(), String> {
            let image = cairo::ImageSurface::try_from(surface).map_err(|_| "not an image")?;
            let mut file = std::fs::File::create(&path).map_err(|e| e.to_string())?;
            image.write_to_png(&mut file).map_err(|e| e.to_string())
        };
        webview.inner().snapshot(
            SnapshotRegion::Visible,
            SnapshotOptions::NONE,
            None::<&webkit2gtk::gio::Cancellable>,
            move |result| {
                let _ = done.send(result.map_err(|e| e.to_string()).and_then(write));
            },
        );
    };
    window.with_webview(take).map_err(|e| e.to_string())?;
    wait.recv_timeout(std::time::Duration::from_secs(10)).map_err(|e| e.to_string())?
}

#[cfg(not(target_os = "linux"))]
fn picture(_: &WebviewWindow, _: PathBuf) -> Result<(), String> {
    Err("pictures are taken on Linux only".into())
}
