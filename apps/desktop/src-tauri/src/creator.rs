//! What Creator mode needs besides the engine itself: audio files from the disk, sent to the engine's queue, what it
//! remembers, and what the editor keeps with the app. Everything else the page asks the engine directly.

use std::{
    collections::BTreeMap,
    fs::File,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use uk_store::documents::{Document, UsdbDocument};

use crate::commands::{Answer, away, told};
use crate::desktop::Desktop;

/// What the engine can read (through ffmpeg).
const AUDIO: [&str; 14] = ["mp3", "ogg", "oga", "opus", "wav", "m4a", "aac", "flac", "wma", "aif", "aiff", "mp4", "webm", "mkv"];

/// More files than this in one folder are somebody's whole disk, not an evening's songs.
const MOST_FILES: usize = 2000;

/// Kept for the next time, in `creator.json`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct CreatorDocument {
    /// The language new songs are sung in, as chosen last ("en").
    pub language: Option<String>,
    /// Songs were waiting when the app was last seen: the engine starts with the app and goes on.
    pub unfinished: bool,
}

impl Document for CreatorDocument {
    const NAME: &str = "creator";

    fn first_start() -> Self {
        Self::default()
    }
}

/// Small texts the editor keeps by key, in `editor.json`: its tools, and for each song the flags, the notes and the view.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct EditorDocument {
    values: BTreeMap<String, String>,
}

impl Document for EditorDocument {
    const NAME: &str = "editor";

    fn first_start() -> Self {
        Self::default()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
pub struct AudioFile {
    pub path: String,
    /// The file's name, for the list.
    pub name: String,
}

#[tauri::command]
pub fn creator_document(desktop: State<Desktop>) -> CreatorDocument {
    CreatorDocument::load(&desktop.store)
}

#[tauri::command]
pub fn save_creator_document(desktop: State<Desktop>, document: CreatorDocument) -> Answer<()> {
    told(document.save(&desktop.store))
}

#[tauri::command]
pub fn editor_setting(desktop: State<Desktop>, key: String) -> Option<String> {
    EditorDocument::load(&desktop.store).values.remove(&key)
}

/// Not `async`: such commands run one after another, so two changes cannot lose one another.
#[tauri::command]
pub fn save_editor_setting(desktop: State<Desktop>, key: String, value: String) -> Answer<()> {
    let mut document = EditorDocument::load(&desktop.store);
    if value.is_empty() {
        document.values.remove(&key);
    } else {
        document.values.insert(key, value);
    }
    told(document.save(&desktop.store))
}

/// Asks for a folder.
#[tauri::command]
pub async fn choose_folder(app: AppHandle, title: String) -> Answer<Option<String>> {
    away(app, move |app, _| {
        let window = app.get_webview_window("main").ok_or("no window")?;
        let chosen = app.dialog().file().set_title(title).set_parent(&window).blocking_pick_folder();
        chosen.map(|folder| folder.into_path().map(|path| path.display().to_string()).map_err(|e| e.to_string())).transpose()
    })
    .await?
}

/// The songs among what was dropped on the window: files as they are, folders with everything in them.
#[tauri::command]
pub async fn find_audio(app: AppHandle, paths: Vec<String>) -> Answer<Vec<AudioFile>> {
    away(app, move |_, _| audio_in(&paths)).await
}

/// Asks for audio files, or for a folder of them. Nothing: none was chosen.
#[tauri::command]
pub async fn choose_audio(app: AppHandle, title: String, folder: bool) -> Answer<Vec<AudioFile>> {
    away(app, move |app, _| {
        let window = app.get_webview_window("main").ok_or("no window")?;
        let dialog = app.dialog().file().set_title(title).set_parent(&window);
        let chosen = if folder {
            dialog.blocking_pick_folder().map(|folder| vec![folder])
        } else {
            dialog.add_filter("Audio", &AUDIO).blocking_pick_files()
        };
        let paths = chosen.unwrap_or_default().into_iter().map(|path| path.into_path().map_err(|e| e.to_string()));
        let paths: Vec<String> = paths.map(|path| path.map(|p| p.display().to_string())).collect::<Result<_, _>>()?;
        Ok(audio_in(&paths))
    })
    .await?
}

/// Sends a file to the engine as a new song and gives its session. With a language the song is queued at once; without
/// one it waits for `retry` with settings of its own.
#[tauri::command]
pub async fn upload_song(app: AppHandle, path: String, language: Option<String>) -> Answer<String> {
    away(app, move |_, desktop| {
        let fields = language.iter().map(|language| ("queue_language", language.as_str())).collect::<Vec<_>>();
        let answer = upload(desktop, "upload", Path::new(&path), &fields)?;
        answer["session_id"].as_str().map(str::to_owned).ok_or_else(|| format!("the engine answered {answer}"))
    })
    .await?
}

/// Gives a song whose download failed its audio from a file. It keeps its names, if it has some.
#[tauri::command]
pub async fn upload_mix(app: AppHandle, session: String, path: String) -> Answer<()> {
    away(app, move |_, desktop| {
        upload(desktop, &format!("upload-mix/{session}"), Path::new(&path), &[("keep_names", "true")]).map(|_| ())
    })
    .await?
}

/// Whether the engine has a USDB login, for the chart offer of the editor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct EngineUsdbLogin {
    pub username: String,
    pub configured: bool,
}

/// Gives the engine the USDB login of Song Sources. From here, so that the password never comes into the page.
#[tauri::command]
pub async fn give_engine_usdb_login(app: AppHandle) -> Answer<EngineUsdbLogin> {
    away(app, |_, desktop| {
        let UsdbDocument { username, password, .. } = UsdbDocument::load(&desktop.store);
        let port = desktop.engine.status().port.ok_or("the song engine is not running")?;
        give_login(
            &format!("http://127.0.0.1:{port}/api/usdb/account"),
            &username.unwrap_or_default(),
            &password.unwrap_or_default(),
        )
    })
    .await?
}

/// Songs are made from USDB's charts by default, so the engine gets the app's login without being told: unless it has one,
/// or somebody signed out there. Nothing waits for it; without a login songs are made as before.
pub fn lend_usdb_login(app: &AppHandle, port: u16) {
    let UsdbDocument { username, password, .. } = UsdbDocument::load(&app.state::<Desktop>().store);
    let (Some(username), Some(password)) = (username, password) else { return };
    std::thread::spawn(move || match lend_login(&format!("http://127.0.0.1:{port}/api/usdb/account"), &username, &password) {
        Ok(true) => log::info!("The engine has the app's USDB login"),
        Ok(false) => {}
        Err(error) => log::warn!("The engine did not take the USDB login: {error}"),
    });
}

fn lend_login(url: &str, username: &str, password: &str) -> Answer<bool> {
    #[derive(Deserialize)]
    struct Now {
        configured: bool,
        #[serde(default)]
        signed_out: bool,
    }
    let answer = ureq::get(url)
        .config()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .call()
        .map_err(|e| e.to_string())?;
    let now: Now = serde_json::from_value(answer_of(answer)?).map_err(|e| e.to_string())?;
    if now.configured || now.signed_out {
        return Ok(false);
    }
    give_login(url, username, password).map(|login| login.configured)
}

fn give_login(url: &str, username: &str, password: &str) -> Answer<EngineUsdbLogin> {
    // An empty name would sign the engine out
    if username.is_empty() || password.is_empty() {
        return Err("no USDB login is stored".into());
    }
    let answer = ureq::post(url)
        .config()
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(5)))
        .build()
        .send_json(serde_json::json!({ "username": username, "password": password }))
        .map_err(|e| e.to_string())?;
    serde_json::from_value(answer_of(answer)?).map_err(|e| e.to_string())
}

fn upload(desktop: &Desktop, endpoint: &str, path: &Path, fields: &[(&str, &str)]) -> Answer<serde_json::Value> {
    let port = desktop.engine.status().port.ok_or("the song engine is not running")?;
    send_file(&format!("http://127.0.0.1:{port}/api/{endpoint}"), path, fields)
        .map_err(|e| format!("{}: {e}", path.file_name().unwrap_or_default().to_string_lossy()))
}

/// The form the engine's upload endpoints take. The file goes from the disk to the socket; it is never in memory whole.
fn send_file(url: &str, path: &Path, fields: &[(&str, &str)]) -> Answer<serde_json::Value> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let size = file.metadata().map_err(|e| e.to_string())?.len();
    let boundary = format!("uk-{:x}", SystemTime::UNIX_EPOCH.elapsed().unwrap_or_default().as_nanos());
    let name =
        path.file_name().unwrap_or_default().to_string_lossy().replace('\\', "_").replace('"', "%22").replace(['\r', '\n'], " ");
    let mut head = String::new();
    for (field, value) in fields {
        head += &format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{field}\"\r\n\r\n{value}\r\n");
    }
    head += &format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"audio\"; filename=\"{name}\"\r\n\
         Content-Type: application/octet-stream\r\n\r\n"
    );
    let tail = format!("\r\n--{boundary}--\r\n");
    let length = head.len() as u64 + size + tail.len() as u64;
    let mut body = Cursor::new(head).chain(file.take(size)).chain(Cursor::new(tail));
    let answer = ureq::post(url)
        .config()
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(5)))
        .build()
        .header("Content-Type", format!("multipart/form-data; boundary={boundary}"))
        .header("Content-Length", length.to_string())
        .send(ureq::SendBody::from_reader(&mut body))
        .map_err(|e| e.to_string())?;
    answer_of(answer)
}

fn answer_of(mut answer: ureq::http::Response<ureq::Body>) -> Answer<serde_json::Value> {
    let status = answer.status();
    let json: serde_json::Value = answer.body_mut().read_json().unwrap_or_default();
    if status.is_success() {
        return Ok(json);
    }
    // Its own errors have a short text in `error` and the explanation in `detail`
    Err(json["detail"].as_str().map_or_else(|| format!("the engine answered {status}"), str::to_owned))
}

fn audio_in(paths: &[String]) -> Vec<AudioFile> {
    let mut found = Vec::new();
    for path in paths.iter().map(PathBuf::from) {
        if path.is_dir() {
            walk(&path, &mut found);
        } else if is_audio(&path) {
            found.push(path);
        }
    }
    let file = |path: PathBuf| AudioFile {
        name: path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        path: path.display().to_string(),
    };
    found.into_iter().map(file).collect()
}

/// In the order of their names. Stems beside a song ("… [VOC].mp3") are not songs of their own.
fn walk(folder: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    let mut entries: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        if found.len() >= MOST_FILES || name.starts_with('.') {
            continue;
        }
        if path.is_dir() && !path.is_symlink() {
            walk(&path, found);
        } else if is_audio(&path) && !["[voc]", "[vocals]", "[instr]", "[instrumental]"].iter().any(|stem| name.contains(stem)) {
            found.push(path);
        }
    }
}

fn is_audio(path: &Path) -> bool {
    path.extension().is_some_and(|e| AUDIO.iter().any(|known| e.eq_ignore_ascii_case(known)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::tests::Listener;

    #[test]
    fn folders_give_their_songs_without_stems() {
        let folder = tempfile::tempdir().unwrap();
        let make = |name: &str| {
            let path = folder.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, "x").unwrap();
            path.display().to_string()
        };
        for name in ["b/B - Two.MP3", "a.ogg", "b/cover.jpg", "b/B - Two [VOC].mp3", ".hidden/x.mp3", "notes.txt"] {
            make(name);
        }
        let names = |paths: &[String]| audio_in(paths).into_iter().map(|f| f.name).collect::<Vec<_>>();
        assert_eq!(names(&[folder.path().display().to_string()]), ["a.ogg", "B - Two.MP3"]);
        // A stem that was dropped itself was meant
        assert_eq!(names(&[make("b/B - Two [VOC].mp3"), make("notes.txt")]), ["B - Two [VOC].mp3"]);
    }

    #[test]
    fn a_file_is_sent_as_the_engine_reads_forms() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("Beyoncé \"Live\".mp3");
        std::fs::write(&path, b"\0sound\xff").unwrap();

        let engine = Listener::start(vec![(200, r#"{"session_id": "ab12"}"#)]);
        let answer = send_file(&engine.url("upload"), &path, &[("queue_language", "pl")]).unwrap();
        assert_eq!(answer["session_id"], "ab12");
        let request = &engine.requests()[0];
        assert!(request.starts_with("POST /api/upload "), "{request}");
        assert!(request.contains("name=\"queue_language\"\r\n\r\npl\r\n"), "{request}");
        assert!(request.contains("filename=\"Beyoncé %22Live%22.mp3\""), "{request}");
        assert!(request.contains("\0sound"), "{request}");
    }

    #[test]
    fn the_login_goes_to_the_engine_and_not_to_the_page() {
        let engine = Listener::start(vec![
            (200, r#"{"username": "ann", "configured": true}"#),
            (400, r#"{"error": "", "detail": "USDB didn't accept it."}"#),
        ]);
        let url = engine.url("usdb/account");
        assert!(give_login(&url, "", "").is_err() && give_login(&url, "ann", "").is_err());
        let answer = give_login(&url, "ann", "secret").unwrap();
        assert_eq!((answer.username.as_str(), answer.configured), ("ann", true));
        assert_eq!(give_login(&url, "ann", "old").err().unwrap(), "USDB didn't accept it.");
        let requests = engine.requests();
        assert_eq!(requests.len(), 2, "without a login nothing is asked");
        assert!(requests[0].contains(r#""secret""#), "{}", requests[0]);
    }

    #[test]
    fn the_engine_is_lent_the_login_unless_it_has_one_or_somebody_signed_out() {
        let engine = Listener::start(vec![
            (200, r#"{"username": "", "configured": false, "signed_out": false}"#),
            (200, r#"{"username": "ann", "configured": true}"#),
            (200, r#"{"username": "bob", "configured": true, "signed_out": false}"#),
            (200, r#"{"username": "", "configured": false, "signed_out": true}"#),
        ]);
        let url = engine.url("usdb/account");
        assert_eq!(lend_login(&url, "ann", "secret"), Ok(true));
        assert_eq!(lend_login(&url, "ann", "secret"), Ok(false));
        assert_eq!(lend_login(&url, "ann", "secret"), Ok(false));
        let sent: Vec<bool> = engine.requests().iter().map(|request| request.contains("secret")).collect();
        assert_eq!(sent, [false, true, false, false]);
    }

    #[test]
    fn the_engines_reason_is_passed_on() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("silent.mp4");
        std::fs::write(&path, b"x").unwrap();
        let engine = Listener::start(vec![(500, r#"{"error": "This file has no sound", "detail": "Use a file with sound"}"#)]);
        assert_eq!(send_file(&engine.url("upload"), &path, &[]), Err("Use a file with sound".into()));
    }
}
