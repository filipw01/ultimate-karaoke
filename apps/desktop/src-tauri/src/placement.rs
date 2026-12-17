//! The window opens where it was closed. Under Wayland a program cannot know or choose its place, only its size.

use tauri::{LogicalSize, PhysicalPosition, WebviewWindow};
use uk_core::window_placement::{ScreenArea, WindowMode, WindowPlacement};

pub const SIZE: (f64, f64) = (1420.0, 860.0);
pub const MIN_SIZE: (f64, f64) = (1100.0, 700.0);

/// For a window that is not visible yet.
pub fn restore(window: &WebviewWindow, saved: Option<&WindowPlacement>) -> tauri::Result<()> {
    let Some(saved) = saved else { return window.center() };
    let screens: Vec<ScreenArea> = window.available_monitors()?.iter().map(area).collect();
    let fitted = saved.fit(&screens, MIN_SIZE.0, MIN_SIZE.1);
    match &fitted {
        Some(place) => {
            window.set_size(LogicalSize::new(place.width, place.height))?;
            window.set_position(PhysicalPosition::new(place.x, place.y))?;
        }
        None => window.center()?,
    }
    if saved.mode != WindowMode::Normal { window.maximize() } else { Ok(()) }
}

/// Where it is now. `before` gives the normal size of a maximised window.
pub fn read(window: &WebviewWindow, before: Option<&WindowPlacement>) -> tauri::Result<WindowPlacement> {
    let mode = if window.is_maximized()? { WindowMode::Maximized } else { WindowMode::Normal };
    if mode == WindowMode::Maximized {
        let normal = before.cloned().unwrap_or(WindowPlacement { width: SIZE.0, height: SIZE.1, ..WindowPlacement::default() });
        return Ok(WindowPlacement { mode, ..normal });
    }
    let size = window.inner_size()?.to_logical::<f64>(window.scale_factor()?);
    let place = window.outer_position().unwrap_or_default();
    let screen = window.current_monitor()?.map(|monitor| area(&monitor));
    Ok(WindowPlacement {
        x: place.x,
        y: place.y,
        width: size.width,
        height: size.height,
        mode,
        screen: screen.as_ref().and_then(|s| s.name.clone()),
        screen_x: screen.as_ref().map_or(0, |s| s.x),
        screen_y: screen.as_ref().map_or(0, |s| s.y),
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
        name: monitor.name().cloned(),
    }
}
