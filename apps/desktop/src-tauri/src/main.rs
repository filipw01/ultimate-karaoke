//! Ultimate Karaoke: one window for singing and making songs. Rust keeps the library, the settings and the engine; the page
//! draws. See ../README.md.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod check;
mod commands;
mod creator;
mod desktop;
mod details;
mod diagnostics;
mod editor_sound;
mod engine;
mod game;
mod history;
mod library_view;
mod loading;
mod making;
mod mirrors;
mod on_news;
mod party;
mod phones;
mod placement;
mod player;
mod room;
mod songbook;
mod sound;
mod stage;
mod system;
mod texts;
mod tv;
mod updates;
mod usdb;
mod usdb_commands;
mod window_icon;
mod youtube;

use std::{path::PathBuf, sync::mpsc, thread, time::Duration};

use tauri::{AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_specta::{Builder, collect_commands, collect_events};
use uk_store::{AppPaths, documents::Document};

use crate::{check::Check, desktop::Desktop, engine::EngineControl, usdb::Site};

/// A check that hangs must not stay on somebody's screen. `--check-seconds <n>`: more, for a run with the real models.
const CHECK_SECONDS: u64 = 170;
const CHECK_CLEANS_UP_WITHIN: Duration = Duration::from_secs(15);

fn specta_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new()
        .commands(collect_commands![
            commands::app_info,
            commands::whats_new,
            updates::check_app_update,
            updates::install_app_update,
            updates::cancel_app_update,
            diagnostics::watch_page,
            diagnostics::page_answers,
            diagnostics::log_page_fault,
            diagnostics::log_problem,
            diagnostics::count_crash_reports,
            diagnostics::show_newest_crash_report,
            commands::app_texts,
            commands::choose_language,
            commands::save_settings,
            commands::songs,
            commands::query_songs,
            commands::marks,
            commands::set_mark,
            commands::song_details,
            commands::show_song_in_folder,
            commands::open_song_on_youtube,
            commands::open_link,
            commands::open_folder,
            commands::sources,
            commands::add_source,
            commands::rescan_source,
            commands::set_source_enabled,
            commands::remove_source,
            commands::open_source_folder,
            stage::party,
            stage::set_new_songs_for,
            stage::enqueue,
            stage::remove_from_queue,
            stage::move_in_queue,
            stage::clear_queue,
            stage::set_who_sings,
            stage::name_singers,
            stage::add_singer,
            stage::accept_request,
            stage::dismiss_request,
            stage::load_song,
            stage::cancel_loading,
            stage::load_failures,
            usdb_commands::usdb_state,
            usdb_commands::connect_usdb,
            usdb_commands::disconnect_usdb,
            usdb_commands::sync_usdb,
            usdb_commands::stop_usdb_sync,
            usdb_commands::set_usdb_enabled,
            usdb_commands::set_texts_mode,
            usdb_commands::pause_texts,
            usdb_commands::open_texts_folder,
            usdb_commands::choose_texts_folder,
            usdb_commands::reset_texts_folder,
            usdb_commands::open_song_on_usdb,
            system::back_up,
            system::restore,
            system::open_data_folder,
            system::open_log_folder,
            system::open_todays_log,
            system::set_unsaved_work,
            system::quit,
            commands::engine_status,
            commands::start_engine,
            commands::stop_engine,
            commands::set_engine_in_use,
            commands::open_engine_log,
            creator::creator_document,
            creator::save_creator_document,
            creator::editor_setting,
            creator::save_editor_setting,
            creator::find_audio,
            creator::choose_audio,
            creator::choose_folder,
            creator::upload_song,
            creator::upload_mix,
            creator::give_engine_usdb_login,
            sound::core_now_ms,
            audio::audio_view,
            room::room_settings,
            audio::set_mic,
            audio::add_player,
            audio::remove_player,
            audio::set_player_difficulty,
            audio::turn_player_knob,
            audio::set_mix_muted,
            audio::test_mics,
            audio::stop_mic_tests,
            audio::refresh_devices,
            audio::mic_check,
            audio::calibrate,
            audio::calibrate_all,
            audio::stop_calibration,
            audio::choose_output,
            audio::set_volume,
            audio::set_output_latency,
            audio::start_sync_test,
            audio::stop_sync_test,
            audio::listen_to_levels,
            audio::stop_levels,
            player::transport_state,
            player::transport,
            player::skip_to,
            player::set_lyrics_hiding,
            player::set_speed_round,
            player::set_speed,
            player::set_track_gains,
            player::agree_to_singers,
            player::preview,
            player::listen_to_song,
            player::toggle_preview,
            player::seek_preview,
            player::close_preview,
            editor_sound::editor_listen,
            editor_sound::editor_open,
            editor_sound::editor_close,
            editor_sound::editor_send,
            editor_sound::editor_peaks,
            editor_sound::editor_pitch_line,
            editor_sound::editor_vocal_trace,
            editor_sound::editor_reload,
            editor_sound::editor_microphones,
            editor_sound::editor_open_microphone,
            editor_sound::editor_close_microphone,
            editor_sound::editor_set_gain,
            editor_sound::editor_record,
            editor_sound::editor_stop_recording,
            editor_sound::editor_play_take,
            sound::music,
            sound::switch_music,
            sound::skip_music,
            songbook::songbook,
            songbook::switch_songbook,
            songbook::new_songbook_pin,
            songbook::report_tv_controls,
            songbook::set_songbook_port,
            youtube::yt_dlp,
            youtube::update_yt_dlp,
            making::host::youtube_line,
            making::host::ask_youtube_now,
            game::game_layer,
            game::back_to_tv,
            game::show_songbook_code,
            game::watch_game,
            game::stop_watching_game,
            game::set_video_hole,
            game::video_stats,
            game::preview_video,
            game::song_drift,
            game::song_hearing,
            history::song_numbers,
            history::sessions,
            history::end_the_evening,
            history::remove_singer,
            history::remove_session,
            history::set_singer_name,
            history::session_summary,
            history::score_lines,
            check::check_report,
            check::check_picture,
            check::check_finish,
            check::check_close,
            check::check_singing,
            stage::check_request,
            tv::picture_ahead,
            tv::listen_between_songs,
        ])
        .events(collect_events![
            desktop::LibraryChanged,
            desktop::Notice,
            desktop::NotCalibrated,
            commands::Scanning,
            engine::EngineChanged,
            party::PartyChanged,
            loading::FailuresChanged,
            usdb::UsdbChanged,
            game::GameLayerChanged,
            audio::AudioChanged,
            player::TransportStateChanged,
            player::PreviewChanged,
            sound::MusicChanged,
            songbook::SongbookChanged,
            youtube::YtDlpChanged,
            youtube::SongFailed,
            making::host::YoutubeLineChanged,
            system::QuitAsked,
            diagnostics::Fault,
            diagnostics::AreYouThere,
            history::SongNumbers,
            history::SessionsChanged,
            history::EveningEnded,
            tv::PictureChanged,
            tv::PhoneAsked,
        ])
        // Floats are exported as `number | null`, because JSON turns NaN and infinity into null. We never send those.
        .semantic_types(specta_typescript::semantic::Configuration::empty().enable_lossless_floats())
}

fn export_bindings() -> Result<(), Box<dyn std::error::Error>> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/bindings.ts");
    specta_builder().export(specta_typescript::Typescript::default(), path)?;
    println!("wrote {path}");
    Ok(())
}

/// The word after `name` on the command line.
fn option(name: &str) -> Option<PathBuf> {
    let mut words = std::env::args_os().skip_while(|word| word != name);
    words.next()?;
    words.next().map(PathBuf::from)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(windows)]
    if let Some(dir) = std::env::current_exe()?.parent().filter(|dir| dir.join("VERSION").is_file()) {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let paths = std::iter::once(dir.to_owned()).chain(std::env::split_paths(&path));
        // SAFETY: before the first thread. Workshop subprocesses also need FFmpeg.
        unsafe {
            std::env::set_var("PATH", std::env::join_paths(paths)?);
            std::env::set_var("PYTHONNOUSERSITE", "1");
            std::env::set_var("PYTHONDONTWRITEBYTECODE", "1");
            std::env::remove_var("PYTHONHOME");
            std::env::remove_var("PYTHONPATH");
        }
    }
    // Finder launches without Homebrew on PATH. Do this before starting any threads.
    #[cfg(target_os = "macos")]
    if let Some(path) = std::env::var_os("PATH") {
        let natives = std::env::current_exe()?.parent().unwrap().join("../Resources/natives");
        let paths = if natives.is_dir() {
            vec![natives]
        } else {
            vec![PathBuf::from("/opt/homebrew/bin"), PathBuf::from("/usr/local/bin")]
        };
        let joined = std::env::join_paths(paths.into_iter().chain(std::env::split_paths(&path)))?;
        unsafe { std::env::set_var("PATH", joined) };
    }
    // SAFETY: there is no other thread yet.
    unsafe { uk_audio::port_audio::use_short_pipewire_cycle() };
    if std::env::args().any(|word| word == "--export-bindings") {
        return export_bindings();
    }

    let data = option("--data-dir");
    let check = Check { folder: option("--check"), part: option("--check-part").map(|part| part.display().to_string()) };
    // For a check that hangs: it must not leave its engine running
    let (tell_app, told_app) = mpsc::channel::<AppHandle>();
    if let Some(folder) = &check.folder {
        std::fs::create_dir_all(folder)?;
        let seconds = option("--check-seconds").and_then(|s| s.to_str()?.parse().ok()).unwrap_or(CHECK_SECONDS);
        thread::spawn(move || {
            thread::sleep(Duration::from_secs(seconds));
            eprintln!("[check] {seconds} s are over, closing. A screen that is off draws nothing: is it on?");
            let (tell_end, told_end) = mpsc::channel();
            thread::spawn(move || {
                told_app.try_iter().for_each(|app| commands::stop_everything(&app));
                let _ = tell_end.send(());
            });
            let _ = told_end.recv_timeout(CHECK_CLEANS_UP_WITHIN);
            std::process::exit(3);
        });
    }
    let paths = match &data {
        Some(folder) => AppPaths::below(&std::path::absolute(folder)?)?,
        None => AppPaths::of_user()?,
    };
    let site = match option("--usdb-url") {
        Some(url) => Site::At(url.display().to_string()),
        // A check never asks the real site
        None if check.is_on() => Site::Nowhere,
        None => Site::Usdb,
    };
    let faults = diagnostics::start(&paths.logs);
    let system = sysinfo::System::long_os_version().unwrap_or_else(|_| std::env::consts::OS.into());
    log::info!("Ultimate Karaoke {} on {system}, data in {}", updates::version(), paths.data.display());

    let mut builder = tauri::Builder::default();
    // Two apps on one data folder would overwrite each other's settings. A folder of its own is for tests.
    if data.is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize().and_then(|()| window.set_focus());
            }
        }));
    }
    #[cfg(any(target_os = "macos", all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    let builder = builder.plugin(tauri_plugin_updater::Builder::new().build()).manage(updates::Pending::default());
    let specta = specta_builder();
    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(specta.invoke_handler())
        .register_asynchronous_uri_scheme_protocol("picture", |context, request, responder| {
            let app = context.app_handle().clone();
            tauri::async_runtime::spawn_blocking(move || {
                let id = percent_decoded(request.uri().path().trim_start_matches('/'));
                responder.respond(match id.as_str() {
                    "stage/background" => game::serve_background(&app),
                    id if id.starts_with("video/") => {
                        let range = request.headers().get("range").and_then(|range| range.to_str().ok());
                        details::serve_video(app.state::<Desktop>().song(&id["video/".len()..]), range)
                    }
                    id => match id.strip_prefix("cover/") {
                        Some(id) => details::serve_cover(app.state::<Desktop>().song(id)),
                        None => details::serve_picture(app.state::<Desktop>().song(id), |video| {
                            app.state::<youtube::YouTube>().thumbnail(video)
                        }),
                    },
                });
            });
        })
        .setup(move |app| {
            specta.mount_events(app)?;
            let quiet = check.is_on();
            app.manage(check);
            diagnostics::watch(app.handle(), faults);
            let _ = tell_app.send(app.handle().clone());
            open(app.handle(), paths, site, quiet)?;
            Ok(())
        })
        .build(tauri::generate_context!())?
        .run(|app, event| match event {
            RunEvent::WindowEvent { label, event: WindowEvent::CloseRequested { api, .. }, .. } if label == "main" => {
                remember_window(app);
                if system::wait_for_the_page(app) {
                    api.prevent_close();
                }
            }
            RunEvent::Exit => {
                game::let_go(app);
                songbook::stop(app);
                sound::stop(app);
                commands::stop_everything(app);
            }
            _ => {}
        });
    Ok(())
}

fn open(app: &AppHandle, paths: AppPaths, site: Site, quiet: bool) -> Result<(), Box<dyn std::error::Error>> {
    let idle = option("--engine-idle-seconds").and_then(|s| s.to_str()?.parse().ok()).map(Duration::from_secs);
    let engine = EngineControl::new(&paths.data, option("--engine-python"), option("--engine-folder"), idle);
    let desktop = Desktop::open(app, paths, engine, site).map_err(|e| e.to_string())?;
    let placement = desktop.document().main_window;
    let usdb = desktop.usdb.clone();
    app.manage(desktop);
    usdb.start(app);
    youtube::start(app, &app.state::<Desktop>().paths, quiet)?;
    app.manage(audio::LevelMeters::default());
    on_news::start(app);
    sound::start(app, !quiet || std::env::args().any(|word| word == "--check-sound"));
    phones::start(app);

    let size = if quiet && std::env::args().any(|arg| arg == "--check-compact") { (1280., 720.) } else { placement::SIZE };
    let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
        .title(updates::window_title())
        .inner_size(size.0, size.1)
        .min_inner_size(placement::MIN_SIZE.0, placement::MIN_SIZE.1)
        .visible(false)
        // The page is see-through where a song's video is
        .transparent(true)
        // A check does not take the keyboard from whoever works here.
        .focused(!quiet)
        .build()?;
    window_icon::set(&window);
    placement::restore(&window, placement.as_ref())?;
    window.show()?;
    game::start(app, &window);
    on_news::look_at_all(app);

    let app = app.clone();
    thread::spawn(move || {
        let desktop = app.state::<Desktop>();
        desktop.engine.attach(&app);
        songbook::start(&app, &desktop.paths.cache.join("phone-texts"), !quiet);
        if let Ok(sound) = sound::sound(&app) {
            sound.show.desk.warn_missing_mics();
        }
        if creator::CreatorDocument::load(&desktop.store).unfinished {
            desktop.engine.start(&app);
        }
        desktop.catch_up();
        // For the first start from a terminal, and for checks
        if let Some(folder) = option("--songs")
            && let Err(e) = commands::add_folder(&app, &desktop, &folder)
        {
            log::warn!("{} could not be added: {e}", folder.display());
        }
    });
    Ok(())
}

fn remember_window(app: &AppHandle) {
    let (Some(window), Some(desktop)) = (app.get_webview_window("main"), app.try_state::<Desktop>()) else { return };
    let before = desktop.document().main_window;
    match placement::read(&window, before.as_ref()) {
        Ok(place) => {
            if let Err(e) = desktop.change_document(|document| document.main_window = Some(place)) {
                log::warn!("The window's place could not be saved: {e}");
            }
        }
        Err(e) => log::warn!("The window's place is not known: {e}"),
    }
}

/// `%20` and the like, as `encodeURIComponent` writes them.
fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let code = (bytes[i] == b'%').then(|| text.get(i + 1..i + 3)).flatten().and_then(|hex| u8::from_str_radix(hex, 16).ok());
        decoded.push(code.unwrap_or(bytes[i]));
        i += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

#[cfg(test)]
mod tests {
    use super::percent_decoded;

    #[test]
    fn song_ids_survive_the_address() {
        let id = "a1::/songs/Beyoncé – 100% (Live)/x#1?.txt";
        let address = "a1%3A%3A%2Fsongs%2FBeyonc%C3%A9%20%E2%80%93%20100%25%20(Live)%2Fx%231%3F.txt";
        assert_eq!(percent_decoded(address), id);
        assert_eq!(percent_decoded("50%"), "50%");
    }

    /// The page is compiled against this file.
    #[test]
    fn the_bindings_are_up_to_date() {
        let path = std::env::temp_dir().join(format!("uk-bindings-{}.ts", std::process::id()));
        super::specta_builder().export(specta_typescript::Typescript::default(), &path).unwrap();
        let now = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(now, include_str!("../../src/bindings.ts"), "run `npm run bindings`");
    }
}
