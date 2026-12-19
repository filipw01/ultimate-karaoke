//! The log, and what tells the host that something went wrong. The rules are in `uk_app::diagnostics`.

use std::path::Path;
use std::sync::OnceLock;
use std::sync::mpsc::{Receiver, channel};

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;
use tauri_specta::Event;
use uk_app::diagnostics::{AppLog, HangWatch, crash_report_folder, crash_reports, log_faults, watch_memory};

use crate::commands::{Answer, away};
use crate::desktop::send;

/// A part of the app failed that should not be able to; the rest goes on.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct Fault {
    pub what: String,
}

/// Answered with [`page_answers`].
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct AreYouThere;

/// First of all. The faults are told once [`watch`] has a window for them.
pub fn start(logs: &Path) -> Receiver<String> {
    AppLog::new(logs).start();
    let (tell, told) = channel();
    // On the thread that failed, which may hold anything: only passed on
    log_faults(move |what| drop(tell.send(what.into())));
    told
}

pub fn watch(app: &AppHandle, faults: Receiver<String>) {
    let of_faults = app.clone();
    let tell = move || faults.iter().for_each(|what| send(&of_faults, Fault { what }));
    let started = std::thread::Builder::new().name("faults".into()).spawn(tell).map(drop).and_then(|()| watch_memory());
    let app = app.clone();
    let window = HangWatch::start("The window", move |watch| {
        let watch = watch.clone();
        app.run_on_main_thread(move || watch.answered()).is_ok()
    });
    if let Err(e) = started.and(window.map(drop)) {
        log::warn!("Not everything that watches the app could start: {e}");
    }
}

static PAGE: OnceLock<HangWatch> = OnceLock::new();

/// The page listens for [`AreYouThere`] from now on.
#[tauri::command]
pub fn watch_page(app: AppHandle) {
    let ask = move |_: &HangWatch| app.get_webview_window("main").is_some() && AreYouThere.emit(&app).is_ok();
    if PAGE.get().is_none() {
        match HangWatch::start("The page", ask) {
            Ok(watch) => drop(PAGE.set(watch)),
            Err(e) => log::warn!("The page is not watched: {e}"),
        }
    }
}

#[tauri::command]
pub fn page_answers() {
    if let Some(watch) = PAGE.get() {
        watch.answered();
    }
}

/// An error nobody in the page expected.
#[tauri::command]
pub fn log_page_fault(what: String) {
    log::error!("Fault in the page: {what}");
}

/// The raw words of an error the host was told about in a person's words.
#[tauri::command]
pub fn log_problem(what: String) {
    log::warn!("Told the host: {what}");
}

/// How many macOS wrote about this app. Other systems keep none in a place like this.
#[tauri::command]
pub async fn count_crash_reports(app: AppHandle) -> Answer<u32> {
    away(app, |_, _| reports().len() as u32).await
}

#[tauri::command]
pub async fn show_newest_crash_report(app: AppHandle) -> Answer<()> {
    away(app, |app, _| match reports().first() {
        Some(newest) => app.opener().reveal_item_in_dir(newest).map_err(|e| e.to_string()),
        None => Ok(()),
    })
    .await?
}

fn reports() -> Vec<std::path::PathBuf> {
    let program = std::env::current_exe().ok().and_then(|path| Some(path.file_name()?.to_string_lossy().into_owned()));
    crash_report_folder().zip(program).map(|(folder, program)| crash_reports(&folder, &program)).unwrap_or_default()
}
