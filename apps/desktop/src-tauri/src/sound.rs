//! Everything that is heard: the desk and the stage, the players of the songs, the music between them. Where it cannot
//! start, the app goes on without it and says why.

use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager};
use tauri_specta::Event;
use uk_app::editor_audio::fetch_from_engine;
use uk_app::playback::{Media, Music, MusicView, Playback};
use uk_app::stage::GameDefaults;
use uk_app::{Parts, Show};
use uk_audio::phones::{PhoneBackend, WithPhones};
use uk_audio::port_audio::PortAudioBackend;
use uk_core::songs::Song;
use uk_media::mpv::MpvPlayerFactory;
use uk_media::youtube::YouTubeResolver;
use uk_store::documents::Document;

use crate::commands::{Answer, away, told};
use crate::desktop::{Desktop, lock};
use crate::youtube::YouTube;
use crate::{game, on_news};

/// Clones are the same sound. It ends with the last one, in the order of the fields.
#[derive(Clone)]
pub struct Sound {
    pub music: Arc<Music>,
    pub playback: Arc<Playback>,
    pub show: Arc<Show>,
    pub media: Arc<Media>,
    /// The phones that are microphones; the desk hears them beside the computer's.
    pub phones: Arc<PhoneBackend>,
    /// Looks every video up once, for the stage and for the phones.
    pub youtube: YouTubeResolver,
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
    let computer = Arc::new(PortAudioBackend::new().map_err(|e| e.to_string())?);
    let phones = PhoneBackend::start();
    let backend = Arc::new(WithPhones { computer, phones: phones.clone() });
    let youtube = YouTubeResolver::new({
        let app = app.clone();
        move || app.state::<YouTube>().programs()
    });
    // `--library-dir <folder>`: where libmpv is, if not with the system's libraries.
    let folders: Vec<PathBuf> = crate::option("--library-dir").into_iter().collect();
    #[cfg(target_os = "macos")]
    let folders = {
        let mut dirs = folders;
        if let Ok(exe) = std::env::current_exe() {
            dirs.push(exe.parent().unwrap().join("../Frameworks"));
        }
        dirs
    };
    let players = MpvPlayerFactory::new(&folders, youtube.clone()).map_err(|e| e.to_string())?;
    log::info!("mpv {}", players.version());
    let media = Media::new(Arc::new(players));
    crate::tv::tell_pictures(app, &media.game);

    let parts = Parts {
        backend,
        speakers: media.clone(),
        store: desktop.store.clone(),
        send: Box::new({
            let app = app.clone();
            move |message| game::send(&app, message)
        }),
        fetch: fetch_from_engine(),
    };
    let show = Arc::new(Show::start(parts, {
        let app = app.clone();
        move |event| on_news::show(&app, event)
    }));
    // On a thread of its own: it may be said while the desk or a server holds something
    let (came_or_went, coming_and_going) = std::sync::mpsc::channel();
    phones.on_change(move || {
        let _ = came_or_went.send(());
    });
    let desk = show.desk.clone();
    std::thread::Builder::new()
        .name("phones come".into())
        .spawn(move || coming_and_going.iter().for_each(|()| desk.phones_changed()))
        .map_err(|e| e.to_string())?;
    let playback = Playback::start(media.clone(), show.stage.clone(), missing_drive(app), {
        let app = app.clone();
        move |event| on_news::playback(&app, event)
    });

    let defaults = lock(&desktop.party).defaults.clone();
    show.desk.voices_gain(defaults.voices);
    show.stage.hold_picture(defaults.hold_picture);
    playback.starting_gains(defaults.vocals, defaults.music);
    media.between_gain(show.desk.view().output.game.gain, defaults.between);
    let is_wanted = !desktop.document().disable_background_music && !app.state::<crate::check::Check>().is_on();
    let desk = show.desk.clone();
    let is_measuring = move || {
        let view = desk.view();
        view.output.sync_test_runs || view.input.calibration.is_some_and(|calibration| calibration.running)
    };
    let (of_songs, of_news) = (app.clone(), app.clone());
    let songs = move || songs_for_music(&of_songs);
    let music = Music::start(&media, &playback, is_wanted, is_measuring, songs, move || on_news::music(&of_news));
    Ok(Sound { music: Arc::new(music), playback: Arc::new(playback), show, media, youtube, phones })
}

/// The name of the drive a song is on, if it is not plugged in now.
fn missing_drive(app: &AppHandle) -> impl Fn(&Song) -> Option<String> + Send + Sync + 'static {
    let app = app.clone();
    move |song| {
        let library = &app.state::<Desktop>().library;
        let is_gone = song.usdb_id.is_none() && !library.is_reachable_now(&song.source_id);
        is_gone.then(|| library.source_label(&song.source_id))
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

/// The music between the songs. Another song, none, or switched on or off.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct MusicChanged(pub MusicView);

/// None: the app runs without sound.
#[tauri::command]
pub async fn music(app: AppHandle) -> Answer<Option<MusicView>> {
    away(app, |app, _| sound(app).ok().map(|sound| sound.music.view())).await
}

#[tauri::command]
pub async fn switch_music(app: AppHandle, on: bool) -> Answer<()> {
    away(app, move |app, desktop| set_music(desktop, &sound(app)?, on)).await?
}

/// Another song, if one is heard.
#[tauri::command]
pub async fn skip_music(app: AppHandle) -> Answer<()> {
    away(app, |app, _| sound(app).map(|sound| sound.music.skip())).await?
}

/// Also after a restart. The settings' slider at 0 % switches it off: switched on again it must be heard.
pub fn set_music(desktop: &Desktop, sound: &Sound, on: bool) -> Answer<()> {
    if on {
        let mut party = lock(&desktop.party);
        if party.defaults.between <= 0. {
            let next = GameDefaults { between: GameDefaults::default().between, ..party.defaults.clone() };
            told(next.save(&desktop.store))?;
            sound.media.between_gain(sound.show.desk.view().output.game.gain, next.between);
            party.defaults = next;
        }
    }
    sound.music.set_enabled(on);
    told(desktop.change_document(|document| document.disable_background_music = !on))
}

/// The clock all times of the messages are on. The page asks some twenty times and takes the quickest answer.
#[tauri::command]
pub fn core_now_ms() -> f64 {
    uk_app::core_now_ms()
}
