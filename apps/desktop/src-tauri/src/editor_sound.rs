//! The editor's sound: the commands `packages/editor/src/core-audio.ts` calls, over `show.editor`.

// One line for each command, most of which answer nothing
#![allow(clippy::unit_arg)]

use tauri::AppHandle;
use tauri::ipc::{Channel as PageChannel, Response};
use uk_app::editor_audio::{Addresses, EditorAudio, EditorCommand, EditorMessage, Microphone, Opened, SongRange, Source};

use crate::commands::{Answer, away};
use crate::sound::sound;

/// Away from the window's thread: most calls wait for a file or a device.
async fn editor<T: Send + 'static>(app: AppHandle, call: impl FnOnce(&EditorAudio) -> Answer<T> + Send + 'static) -> Answer<T> {
    away(app, |app, _| call(&sound(app)?.show.editor)).await?
}

#[tauri::command]
pub fn editor_listen(app: AppHandle, channel: PageChannel<EditorMessage>) -> Answer<()> {
    Ok(sound(&app)?.show.editor.listen(move |message| drop(channel.send(message))))
}

#[tauri::command]
pub async fn editor_open(app: AppHandle, addresses: Addresses) -> Answer<Opened> {
    editor(app, move |editor| editor.open(&addresses)).await
}

#[tauri::command]
pub async fn editor_close(app: AppHandle) -> Answer<()> {
    editor(app, |editor| Ok(editor.close())).await
}

/// Not `async`: the order counts. It returns at once.
#[tauri::command]
pub fn editor_send(app: AppHandle, command: EditorCommand) -> Answer<()> {
    sound(&app)?.show.editor.send(command)
}

#[tauri::command]
pub async fn editor_peaks(app: AppHandle, source: Source) -> Answer<Response> {
    editor(app, move |editor| editor.peaks(source).map(Response::new)).await
}

#[tauri::command]
pub async fn editor_pitch_line(app: AppHandle, source: Source) -> Answer<Response> {
    editor(app, move |editor| editor.pitch_line(source).map(Response::new)).await
}

#[tauri::command]
pub async fn editor_vocal_trace(app: AppHandle, source: Source) -> Answer<Response> {
    editor(app, move |editor| editor.vocal_trace(source).map(Response::new)).await
}

#[tauri::command]
pub async fn editor_reload(app: AppHandle, source: Source, address: Option<String>) -> Answer<()> {
    editor(app, move |editor| editor.reload(source, address.as_deref())).await
}

#[tauri::command]
pub async fn editor_microphones(app: AppHandle) -> Answer<Vec<Microphone>> {
    editor(app, |editor| Ok(editor.microphones())).await
}

#[tauri::command]
pub async fn editor_open_microphone(app: AppHandle, id: String, gain: f64) -> Answer<()> {
    editor(app, move |editor| editor.open_microphone(&id, gain)).await
}

#[tauri::command]
pub async fn editor_close_microphone(app: AppHandle) -> Answer<()> {
    editor(app, |editor| Ok(editor.close_microphone())).await
}

#[tauri::command]
pub async fn editor_set_gain(app: AppHandle, gain: f64) -> Answer<()> {
    editor(app, move |editor| Ok(editor.set_gain(gain))).await
}

/// As long as the passage and its lead-in. A WAV file, empty if it was thrown away.
#[tauri::command]
pub async fn editor_record(app: AppHandle, passage: SongRange, lead_in_ms: f64, speed: f64) -> Answer<Response> {
    editor(app, move |editor| editor.record(passage, lead_in_ms, speed).map(Response::new)).await
}

#[tauri::command]
pub async fn editor_stop_recording(app: AppHandle, keep: bool) -> Answer<()> {
    editor(app, move |editor| Ok(editor.stop_recording(keep))).await
}

#[tauri::command]
pub async fn editor_play_take(app: AppHandle, play: bool) -> Answer<()> {
    editor(app, move |editor| editor.play_take(play)).await
}
