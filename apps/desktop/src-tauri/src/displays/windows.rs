//! The windows of the displays, and the picture below each window's page. Everything here asks the window system, which
//! answers on the main thread; only [`with_pictures`] has to be called there.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::mpsc;
use std::time::Duration;

use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use uk_app::playback::ScreenPass;
use uk_core::displays::{DisplayId, ScreenArea, WindowMode, WindowPlacement};
use uk_core::localization::text;
use uk_video_layer::{LayerStats, Rect, VideoLayer, VideoPicture};

use super::rules::{BOTH, Look, SIZE, Screen, Seen};
use super::{Ask, Displays};
use crate::sound::sound;

/// Display 2 opens this far to the right and down, so that both title bars can be reached. In logical pixels.
const CASCADE: f64 = 48.0;
/// Leaving fullscreen is animated on macOS, and a move meanwhile is undone.
const AFTER_FULLSCREEN: Duration = Duration::from_millis(if cfg!(target_os = "macos") { 800 } else { 150 });
/// For the main thread to answer. It is busy for longer only while the app closes.
const PATIENCE: Duration = Duration::from_secs(2);

pub const DJ: &str = "main";

pub fn label(id: DisplayId) -> &'static str {
    match id {
        DisplayId::Beamer1 => "display-1",
        DisplayId::Beamer2 => "display-2",
    }
}

pub fn title(id: DisplayId) -> String {
    text::format("display.window_title", "Ultimate Karaoke — Display {0}", &[id.number().into()])
}

pub fn window(app: &AppHandle, id: DisplayId) -> Option<WebviewWindow> {
    app.get_webview_window(label(id))
}

// ── Looking ─────────────────────────────────────────────────────────────────

/// `None`: the app closes.
pub fn look(app: &AppHandle) -> Option<Look> {
    let (done, wait) = mpsc::channel();
    let main = app.clone();
    app.run_on_main_thread(move || drop(done.send(look_now(&main)))).ok()?;
    wait.recv_timeout(PATIENCE).ok()?
}

fn look_now(app: &AppHandle) -> Option<Look> {
    let dj = app.get_webview_window(DJ)?;
    let monitors = dj.available_monitors().ok()?;
    let main = dj.primary_monitor().ok().flatten();
    let is_same = |a: &tauri::Monitor, b: &tauri::Monitor| a.position() == b.position() && a.name() == b.name();
    let screens = monitors.iter().map(|monitor| Screen {
        area: ScreenArea { name: name_of(monitor, &monitors), ..area(monitor) },
        size: (monitor.size().width, monitor.size().height),
        is_main: main.as_ref().is_some_and(|main| is_same(main, monitor)),
    });
    let screen_of = |window: &WebviewWindow| {
        let its = window.current_monitor().ok()??;
        monitors.iter().position(|monitor| is_same(monitor, &its))
    };
    Some(Look {
        screens: screens.collect(),
        dj_screen: screen_of(&dj),
        windows: BOTH.map(|id| {
            let window = window(app, id)?;
            let size = window.inner_size().ok()?.to_logical::<f64>(window.scale_factor().ok()?);
            Some(Seen {
                position: system::position(&window),
                size: (size.width, size.height),
                mode: system::mode(&window),
                screen: screen_of(&window),
            })
        }),
    })
}

fn area(monitor: &tauri::Monitor) -> ScreenArea {
    let work = monitor.work_area();
    ScreenArea {
        x: work.position.x,
        y: work.position.y,
        width: work.size.width as i32,
        height: work.size.height as i32,
        scaling: monitor.scale_factor(),
        name: None,
    }
}

/// Only a name that tells it from the others: a home is looked for by the name first. Two projectors of one kind, and screens
/// without a name, are told by where they are.
fn name_of(monitor: &tauri::Monitor, all: &[tauri::Monitor]) -> Option<String> {
    let name = monitor.name().filter(|name| !name.trim().is_empty())?;
    let has_it_alone = all.iter().filter(|other| other.name() == Some(name)).count() == 1;
    has_it_alone.then(|| name.clone())
}

// ── Opening and moving ──────────────────────────────────────────────────────

/// Not on the main thread: on Windows a window made there would wait for itself.
pub fn open(app: &AppHandle, id: DisplayId, place: Option<&WindowPlacement>) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::new(app, label(id), WebviewUrl::App("display.html".into()))
        .title(title(id))
        .inner_size(SIZE.0, SIZE.1)
        .transparent(true)
        .visible(false)
        // A check does not take the keyboard from whoever works here.
        .focused(!app.state::<crate::check::Check>().is_on())
        .build()?;
    let events = app.clone();
    window.on_window_event(move |event| {
        let displays = events.state::<Displays>();
        match event {
            WindowEvent::Destroyed => displays.ask(Ask::Closed(id)),
            WindowEvent::Moved(_) | WindowEvent::Resized(_) => displays.ask(Ask::Look),
            _ => {}
        }
    });
    attach(app, &window, &[VideoOf::Game]);
    match place {
        Some(place) => {
            window.set_size(LogicalSize::new(place.width, place.height))?;
            window.set_position(PhysicalPosition::new(place.x, place.y))?;
        }
        None => put_next_to_the_dj(app, &window, id)?,
    }
    window.show()?;
    match place {
        Some(place) if place.mode == WindowMode::FullScreen => fullscreen_on_its_screen(&window, place),
        Some(place) if place.mode == WindowMode::Maximized => window.maximize(),
        _ => Ok(()),
    }
}

/// On the screen the window is on.
pub fn set_fullscreen(app: &AppHandle, id: DisplayId, on: bool, was_maximized: bool) -> tauri::Result<()> {
    let Some(window) = window(app, id) else { return Ok(()) };
    window.set_fullscreen(on)?;
    if !on && was_maximized { window.maximize() } else { Ok(()) }
}

pub fn park(app: &AppHandle, id: DisplayId) -> tauri::Result<()> {
    let Some(window) = window(app, id) else { return Ok(()) };
    to_normal(&window)?;
    window.set_size(LogicalSize::new(SIZE.0, SIZE.1))?;
    put_next_to_the_dj(app, &window, id)
}

pub fn go_home(app: &AppHandle, id: DisplayId, place: &WindowPlacement) -> tauri::Result<()> {
    let Some(window) = window(app, id) else { return Ok(()) };
    to_normal(&window)?;
    window.set_position(PhysicalPosition::new(place.x, place.y))?;
    window.set_size(LogicalSize::new(place.width, place.height))?;
    if place.mode == WindowMode::Normal {
        return Ok(());
    }
    // Once it sits on its screen: fullscreen goes to the screen a window is on.
    std::thread::sleep(AFTER_FULLSCREEN);
    if place.mode == WindowMode::FullScreen { fullscreen_on_its_screen(&window, place) } else { window.maximize() }
}

fn to_normal(window: &WebviewWindow) -> tauri::Result<()> {
    window.set_fullscreen(false)?;
    window.unmaximize()?;
    std::thread::sleep(AFTER_FULLSCREEN);
    Ok(())
}

/// Wayland ignores every position, but not which screen a window fills.
fn fullscreen_on_its_screen(window: &WebviewWindow, place: &WindowPlacement) -> tauri::Result<()> {
    let is_its = |monitor: &tauri::Monitor| area(monitor).x == place.screen_x && area(monitor).y == place.screen_y;
    let at = window.available_monitors()?.iter().position(is_its);
    system::fullscreen_on(window, at)
}

fn put_next_to_the_dj(app: &AppHandle, window: &WebviewWindow, id: DisplayId) -> tauri::Result<()> {
    let dj =
        app.get_webview_window(DJ).and_then(|dj| dj.current_monitor().ok().flatten().or(dj.primary_monitor().ok().flatten()));
    let Some(screen) = dj.map(|monitor| area(&monitor)) else { return window.center() };
    let physical = |logical: f64| (logical * screen.scaling) as i32;
    let cascade = if id == DisplayId::Beamer2 { physical(CASCADE) } else { 0 };
    let middle = |start: i32, room: i32, length: f64| start + ((room - physical(length)) / 2).max(0) + cascade;
    window.set_position(PhysicalPosition::new(middle(screen.x, screen.width, SIZE.0), middle(screen.y, screen.height, SIZE.1)))
}

#[cfg(target_os = "linux")]
mod system {
    use gtk::prelude::*;
    use tauri::WebviewWindow;
    use uk_core::displays::WindowMode;

    pub fn is_wayland(window: &WebviewWindow) -> bool {
        window.gtk_window().is_ok_and(|window| window.display().type_().name() == "GdkWaylandDisplay")
    }

    pub fn position(window: &WebviewWindow) -> Option<(i32, i32)> {
        if is_wayland(window) {
            return None;
        }
        window.outer_position().ok().map(|at| (at.x, at.y))
    }

    /// As the compositor has it, not as it was asked: somebody may have used its own keys.
    pub fn mode(window: &WebviewWindow) -> WindowMode {
        let state = window.gtk_window().ok().and_then(|window| window.window()).map(|window| window.state());
        match state {
            Some(state) if state.contains(gtk::gdk::WindowState::FULLSCREEN) => WindowMode::FullScreen,
            Some(state) if state.contains(gtk::gdk::WindowState::MAXIMIZED) => WindowMode::Maximized,
            _ => WindowMode::Normal,
        }
    }

    /// The only way to a certain screen under Wayland, and only for a window that is not fullscreen yet: KWin leaves one that is
    /// where it is. Tauri does not have it.
    pub fn fullscreen_on(window: &WebviewWindow, screen: Option<usize>) -> tauri::Result<()> {
        let Some(screen) = screen else { return window.set_fullscreen(true) };
        let window = window.clone();
        window.clone().run_on_main_thread(move || {
            if let (Ok(window), Some(all)) = (window.gtk_window(), gtk::gdk::Screen::default()) {
                window.fullscreen_on_monitor(&all, screen as i32);
            }
        })
    }
}

#[cfg(not(target_os = "linux"))]
mod system {
    use tauri::WebviewWindow;
    use uk_core::displays::WindowMode;

    pub fn position(window: &WebviewWindow) -> Option<(i32, i32)> {
        window.outer_position().ok().map(|at| (at.x, at.y))
    }

    pub fn mode(window: &WebviewWindow) -> WindowMode {
        if window.is_fullscreen().unwrap_or_default() {
            WindowMode::FullScreen
        } else if window.is_maximized().unwrap_or_default() {
            WindowMode::Maximized
        } else {
            WindowMode::Normal
        }
    }

    /// It is on that screen already.
    pub fn fullscreen_on(window: &WebviewWindow, _: Option<usize>) -> tauri::Result<()> {
        window.set_fullscreen(true)
    }
}

// ── The picture below the page ──────────────────────────────────────────────

/// Which song's picture a hole of the page shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, specta::Type)]
pub enum VideoOf {
    Game,
    Preview,
}

/// In the order they have to go.
struct Pictures {
    holes: Vec<(VideoOf, Option<ScreenPass>, VideoPicture)>,
    _layer: VideoLayer,
}

thread_local! {
    /// By the window's label. The main thread's.
    static PICTURES: RefCell<HashMap<String, Pictures>> = RefCell::default();
}

/// Later ones lie above.
pub fn attach(app: &AppHandle, window: &WebviewWindow, sources: &'static [VideoOf]) {
    let (app, target) = (app.clone(), window.clone());
    let attached = window.with_webview(move |view| {
        let layer = match system_layer(&target, &view) {
            Ok(layer) => layer,
            Err(e) => return log::warn!("{}: {e}", target.label()),
        };
        let holes = sources.iter().map(|source| {
            let picture = layer.picture();
            let pass = sound(&app).ok().map(|sound| match source {
                VideoOf::Game => sound.playback.show_on(picture.sink()),
                VideoOf::Preview => sound.playback.preview().show_on(picture.sink()),
            });
            (*source, pass, picture)
        });
        let pictures = Pictures { holes: holes.collect(), _layer: layer };
        PICTURES.with_borrow_mut(|all| all.insert(target.label().into(), pictures));
    });
    if let Err(e) = attached {
        log::warn!("{}: no video: {e}", window.label());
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
    VideoLayer::attach(handle.0.cast(), None).map_err(|e| e.to_string())
}

#[cfg(target_os = "macos")]
fn system_layer(_: &WebviewWindow, view: &tauri::webview::PlatformWebview) -> Result<VideoLayer, String> {
    VideoLayer::attach(view.inner().cast(), None).map_err(|e| e.to_string())
}

/// On the main thread. False: this window has no video.
pub fn set_hole(label: &str, source: VideoOf, hole: Option<Rect>) -> bool {
    PICTURES.with_borrow(|all| {
        let picture = all.get(label).and_then(|pictures| pictures.holes.iter().find(|(its, ..)| *its == source));
        if let Some((_, _, picture)) = picture {
            picture.set_rect(hole);
        }
        picture.is_some()
    })
}

/// On the main thread.
pub fn picture_stats() -> Vec<(String, VideoOf, LayerStats)> {
    PICTURES.with_borrow(|all| {
        let of_window = |(label, pictures): (&String, &Pictures)| {
            pictures.holes.iter().map(|(source, _, picture)| (label.clone(), *source, picture.stats())).collect::<Vec<_>>()
        };
        all.iter().flat_map(of_window).collect()
    })
}

/// On the main thread. `None`: every window's, because the app closes.
pub fn take_pictures_away(label: Option<&str>) {
    PICTURES.with_borrow_mut(|all| all.retain(|its, _| label.is_some_and(|label| label != its)));
}
