//! What the page can ask of USDB.

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use crate::commands::{Answer, away, open, told};
use crate::desktop::{Desktop, send};
use crate::mirrors::TextsMode;
use crate::usdb::{UsdbChanged, UsdbState};

#[tauri::command]
pub async fn usdb_state(app: AppHandle) -> Answer<UsdbState> {
    away(app, |_, desktop| desktop.usdb.state(&desktop.library)).await
}

/// Logs in and fetches the song list; returns when that is over. The state tells how it goes.
#[tauri::command]
pub async fn connect_usdb(app: AppHandle, desktop: State<'_, Desktop>, username: String, password: String) -> Answer<bool> {
    let connected = desktop.usdb.clone().connect(&username, &password).await;
    if let Some(port) = desktop.engine.status().port.filter(|_| connected) {
        crate::creator::lend_usdb_login(&app, port);
    }
    Ok(connected)
}

/// Forgets the login and takes the USDB songs out of the library.
#[tauri::command]
pub async fn disconnect_usdb(desktop: State<'_, Desktop>) -> Answer<()> {
    desktop.usdb.clone().disconnect().await;
    Ok(())
}

/// `full`: the whole list again, not only what changed.
#[tauri::command]
pub async fn sync_usdb(desktop: State<'_, Desktop>, full: bool) -> Answer<()> {
    desktop.usdb.clone().sync(full).await;
    Ok(())
}

#[tauri::command]
pub fn stop_usdb_sync(desktop: State<Desktop>) {
    desktop.usdb.stop_sync();
}

#[tauri::command]
pub async fn set_usdb_enabled(app: AppHandle, enabled: bool) -> Answer<()> {
    away(app, move |app, desktop| {
        let result = told(desktop.library.set_usdb_enabled(enabled));
        send(app, UsdbChanged);
        result
    })
    .await?
}

#[tauri::command]
pub async fn set_texts_mode(app: AppHandle, mode: TextsMode) -> Answer<()> {
    away(app, move |app, desktop| {
        let result = told(desktop.usdb.texts.set_mode(mode.into()));
        send(app, UsdbChanged);
        result
    })
    .await?
}

#[tauri::command]
pub async fn pause_texts(app: AppHandle, paused: bool) -> Answer<()> {
    away(app, move |app, desktop| {
        let result = told(desktop.usdb.texts.set_paused(paused));
        send(app, UsdbChanged);
        result
    })
    .await?
}

#[tauri::command]
pub async fn open_texts_folder(app: AppHandle) -> Answer<()> {
    away(app, |app, desktop| {
        let folder = desktop.usdb.texts.folder();
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        open(app, folder)
    })
    .await?
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
pub struct TextsMoved {
    pub files: u32,
    pub folder: String,
}

/// Asks for a folder and moves the song texts there. None: the host chose none.
#[tauri::command]
pub async fn choose_texts_folder(app: AppHandle, title: String) -> Answer<Option<TextsMoved>> {
    away(app, move |app, desktop| {
        let window = app.get_webview_window("main").ok_or("no window")?;
        let Some(folder) = app.dialog().file().set_title(title).set_parent(&window).blocking_pick_folder() else {
            return Ok(None);
        };
        let folder = folder.into_path().map_err(|e| e.to_string())?;
        move_texts(app, desktop, Some(folder)).map(Some)
    })
    .await?
}

/// Back to the app's own folder.
#[tauri::command]
pub async fn reset_texts_folder(app: AppHandle) -> Answer<TextsMoved> {
    away(app, |app, desktop| move_texts(app, desktop, None)).await?
}

fn move_texts(app: &AppHandle, desktop: &Desktop, folder: Option<std::path::PathBuf>) -> Answer<TextsMoved> {
    let files = told(desktop.usdb.texts.move_to(folder))? as u32;
    send(app, UsdbChanged);
    Ok(TextsMoved { files, folder: desktop.usdb.texts.folder().display().to_string() })
}

/// Opens the song's page on USDB in the browser.
#[tauri::command]
pub async fn open_song_on_usdb(app: AppHandle, song_id: String) -> Answer<()> {
    away(app, move |app, desktop| {
        let id = desktop.song(&song_id).and_then(|song| song.usdb_id).ok_or("this song is not from USDB")?;
        let page = format!("{}/index.php?link=detail&id={id}", uk_usdb::html::BASE_URL);
        app.opener().open_url(page, None::<&str>).map_err(|e| e.to_string())
    })
    .await?
}
