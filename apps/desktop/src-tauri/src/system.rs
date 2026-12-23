//! Backup and restore of the settings, and where the app keeps things.

use std::path::Path;
use std::sync::atomic::Ordering;

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use uk_app::diagnostics::newest_log;
use uk_core::localization::text;
use uk_store::settings_backup;

use crate::commands::{Answer, away, open};
use crate::desktop::Desktop;

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
pub struct Backup {
    pub documents: u32,
    pub file: String,
}

/// Asks for a file and writes the settings and marks into it. None: the host chose none.
#[tauri::command]
pub async fn back_up(app: AppHandle, title: String) -> Answer<Option<Backup>> {
    away(app, move |app, desktop| {
        let window = app.get_webview_window("main").ok_or("no window")?;
        let name = format!("UltimateKaraoke-{}.zip", chrono::Local::now().format("%Y-%m-%d"));
        let dialog = app.dialog().file().set_title(title).set_file_name(name).add_filter("ZIP", &["zip"]);
        let Some(file) = dialog.set_parent(&window).blocking_save_file() else { return Ok(None) };
        let file = file.into_path().map_err(|e| e.to_string())?;
        back_up_to(&desktop.paths.settings, &file).map(Some)
    })
    .await?
}

fn back_up_to(settings: &Path, file: &Path) -> Answer<Backup> {
    let failed =
        |e: std::io::Error| text::format("settings.backup_failed", "Could not save the backup: {0}", &[e.to_string().into()]);
    let documents = settings_backup::create(settings, file).map_err(failed)? as u32;
    Ok(Backup { documents, file: file.display().to_string() })
}

/// Asks for a backup; it takes the place of the settings at the next start. False: the host chose none.
#[tauri::command]
pub async fn restore(app: AppHandle, title: String) -> Answer<bool> {
    away(app, move |app, desktop| {
        let window = app.get_webview_window("main").ok_or("no window")?;
        let kind = text::get("settings.restore_file_type", "Ultimate Karaoke backup");
        let dialog = app.dialog().file().set_title(title).add_filter(kind, &["zip"]);
        let Some(file) = dialog.set_parent(&window).blocking_pick_file() else { return Ok(false) };
        let file = file.into_path().map_err(|e| e.to_string())?;
        settings_backup::stage(&file, &desktop.paths.settings).map_err(|e| e.to_string())?;
        Ok(true)
    })
    .await?
}

#[tauri::command]
pub async fn open_data_folder(app: AppHandle) -> Answer<()> {
    away(app, |app, desktop| open(app, desktop.paths.data.clone())).await?
}

/// With today's log chosen, if there is one.
#[tauri::command]
pub async fn open_log_folder(app: AppHandle) -> Answer<()> {
    away(app, |app, desktop| match newest_log(&desktop.paths.logs) {
        Some(log) => app.opener().reveal_item_in_dir(log).map_err(|e| e.to_string()),
        None => open(app, desktop.paths.logs.clone()),
    })
    .await?
}

#[tauri::command]
pub async fn open_todays_log(app: AppHandle) -> Answer<()> {
    away(app, |app, desktop| {
        let log = newest_log(&desktop.paths.logs).ok_or_else(|| text::get("settings.no_log", "No log yet."))?;
        open(app, log)
    })
    .await?
}

/// Somebody closed the window while the page has work to save: it saves, then calls `quit`.
#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct QuitAsked;

/// On: the window does not close before the page has saved.
#[tauri::command]
pub fn set_unsaved_work(desktop: State<Desktop>, on: bool) {
    desktop.unsaved_work.store(on, Ordering::Relaxed);
}

/// True: the window stays for now, the page was asked to save. Only once: a page that does not answer keeps no window open.
pub fn wait_for_the_page(app: &AppHandle) -> bool {
    let asked = app.try_state::<Desktop>().is_some_and(|desktop| desktop.unsaved_work.swap(false, Ordering::Relaxed));
    if asked {
        crate::desktop::send(app, QuitAsked);
    }
    asked
}

#[tauri::command]
pub fn quit(app: AppHandle) {
    app.exit(0);
}
