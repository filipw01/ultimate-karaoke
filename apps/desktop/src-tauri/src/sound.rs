//! Everything that is heard: the desk and the stage, the players of the songs, the music between them. Where it cannot
//! start, the app goes on without it and says why.

use std::path::PathBuf;
use std::sync::Arc;

use tauri::{AppHandle, Manager};
use uk_app::editor_audio::fetch_from_engine;
use uk_app::playback::{Media, Music, Playback};
use uk_app::{Parts, Show};
use uk_audio::port_audio::PortAudioBackend;
use uk_core::songs::Song;
use uk_core::songs::source_availability::not_connected;
use uk_media::mpv::MpvPlayerFactory;
use uk_media::youtube::{YouTubeResolver, YtDlp};

use crate::commands::Answer;
use crate::desktop::{Desktop, lock};
use crate::{displays, on_news};

/// Clones are the same sound. It ends with the last one, in the order of the fields.
#[derive(Clone)]
pub struct Sound {
    pub music: Arc<Music>,
    pub playback: Arc<Playback>,
    pub show: Arc<Show>,
    pub media: Arc<Media>,
}

/// What the app has, or why not.
struct Held(std::sync::Mutex<Answer<Sound>>);

/// The error is a text for the user.
pub fn sound(app: &AppHandle) -> Answer<Sound> {
    let held = app.try_state::<Held>().ok_or("the app is starting")?;
    lock(&held.0).clone()
}

/// Once, with [`Desktop`] there. `wanted`: not in a check, unless it is one with sound (`--check-sound`).
pub fn start(app: &AppHandle, wanted: bool) {
    let started = std::time::Instant::now();
    let sound = if wanted { open(app) } else { Err("a check without sound".into()) };
    match &sound {
        Ok(_) => log::info!("sound after {} ms", started.elapsed().as_millis()),
        Err(e) => log::warn!("No sound: {e}"),
    }
    app.manage(Held(sound.into()));
}

/// The app ends. Nothing plays and no device is open afterwards.
pub fn stop(app: &AppHandle) {
    if let Some(held) = app.try_state::<Held>() {
        let sound = std::mem::replace(&mut *lock(&held.0), Err("the app closes".into()));
        drop(sound);
    }
}

fn open(app: &AppHandle) -> Answer<Sound> {
    let desktop = app.state::<Desktop>();
    let backend = Arc::new(PortAudioBackend::new().map_err(|e| e.to_string())?);
    let youtube = YouTubeResolver::new(|| YtDlp { path: program("yt-dlp"), js_runtime: None });
    // `--library-dir <folder>`: where libmpv is, if not with the system's libraries.
    let folders: Vec<PathBuf> = crate::option("--library-dir").into_iter().collect();
    let players = MpvPlayerFactory::new(&folders, youtube).map_err(|e| e.to_string())?;
    log::info!("mpv {}", players.version());
    let media = Media::new(Arc::new(players));

    let parts = Parts {
        backend,
        speakers: media.clone(),
        store: desktop.store.clone(),
        send: Box::new({
            let app = app.clone();
            move |display, message| displays::send(&app, display, message)
        }),
        fetch: fetch_from_engine(),
    };
    let show = Arc::new(Show::start(parts, {
        let app = app.clone();
        move |event| on_news::show(&app, event)
    }));
    let playback = Playback::start(media.clone(), show.stage.clone(), missing_drive(app), {
        let app = app.clone();
        move |event| on_news::playback(&app, event)
    });

    let is_wanted = !desktop.document().disable_background_music && !app.state::<crate::check::Check>().is_on();
    let desk = show.desk.clone();
    let is_measuring = move || {
        let view = desk.view();
        view.output.sync_test_runs || view.input.calibration.is_some_and(|calibration| calibration.running)
    };
    let (of_songs, of_news) = (app.clone(), app.clone());
    let songs = move || songs_for_music(&of_songs);
    let music = Music::start(&media, &playback, is_wanted, is_measuring, songs, move || on_news::music(&of_news));
    Ok(Sound { music: Arc::new(music), playback: Arc::new(playback), show, media })
}

/// The name of the drive a song is on, if it is not plugged in now.
fn missing_drive(app: &AppHandle) -> impl Fn(&Song) -> Option<String> + Send + Sync + 'static {
    let app = app.clone();
    move |song| {
        let library = &app.state::<Desktop>().library;
        let is_gone = song.usdb_id.is_none() && !library.is_reachable_now(&song.source_id);
        is_gone.then(|| not_connected(&library.source_label(&song.source_id)))
    }
}

/// None that is marked as broken or hidden, or that cannot be read now.
fn songs_for_music(app: &AppHandle) -> Vec<Song> {
    let desktop = app.state::<Desktop>();
    let marked: std::collections::HashSet<String> =
        desktop.marks().into_iter().filter(|mark| mark.broken || mark.blacklisted).map(|mark| mark.song_id).collect();
    let songs = desktop.library.songs();
    let may_play = |song: &&Song| !marked.contains(&song.id) && desktop.library.is_available(&song.source_id);
    songs.iter().filter(may_play).cloned().collect()
}

/// On the search path. The app will bring its own yt-dlp (plan D10).
fn program(name: &str) -> Option<PathBuf> {
    let name = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|folder| folder.join(&name)).find(|file| file.is_file())
}

/// The clock all times of the messages are on. The page asks some twenty times and takes the quickest answer.
#[tauri::command]
pub fn core_now_ms() -> f64 {
    uk_app::core_now_ms()
}
