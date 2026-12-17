use uk_core::window_placement::{ScreenArea, WindowMode, WindowPlacement};

fn screen(x: i32, width: i32, height: i32, scaling: f64, name: Option<&str>) -> ScreenArea {
    ScreenArea { x, y: 0, width, height, scaling, name: name.map(str::to_owned) }
}

/// A laptop (Retina, scaling 2) …
fn laptop() -> ScreenArea {
    screen(0, 3420, 2140, 2.0, None)
}

/// … and an external monitor to its right.
fn monitor() -> ScreenArea {
    screen(3420, 1920, 1080, 1.0, None)
}

fn projector() -> ScreenArea {
    screen(3420, 1920, 1080, 1.0, Some("Epson Projector"))
}

fn at(x: i32, y: i32, width: f64, height: f64, mode: WindowMode) -> WindowPlacement {
    WindowPlacement { x, y, width, height, mode, ..Default::default() }
}

fn on(name: &str, screen_x: i32, placement: WindowPlacement) -> WindowPlacement {
    WindowPlacement { screen: Some(name.to_owned()), screen_x, screen_y: 0, ..placement }
}

fn place(p: &WindowPlacement) -> (i32, i32, f64, f64, WindowMode) {
    (p.x, p.y, p.width, p.height, p.mode)
}

#[test]
fn on_a_connected_screen_is_kept() {
    let saved = at(100, 80, 1400.0, 860.0, WindowMode::Normal);
    assert_eq!(place(&saved), place(&saved.fit(&[laptop(), monitor()], 1100.0, 700.0).unwrap()));
}

#[test]
fn on_the_external_monitor_is_kept() {
    let saved = at(3500, 50, 1200.0, 800.0, WindowMode::Maximized);
    assert_eq!(place(&saved), place(&saved.fit(&[laptop(), monitor()], 1100.0, 700.0).unwrap()));
}

#[test]
fn is_connected_follows_its_screen() {
    // A display on the external monitor: unplugged → lost; plugged back in (even moved to the left) → back.
    let home = on("ARZOPA", 3420, at(3500, 50, 1200.0, 800.0, WindowMode::FullScreen));
    assert!(home.is_connected(&[laptop(), screen(3420, 1920, 1080, 1.0, Some("ARZOPA"))]));
    assert!(!home.is_connected(&[laptop()]));
    assert!(home.is_connected(&[laptop(), screen(-1920, 1920, 1080, 1.0, Some("ARZOPA"))]));
}

#[test]
fn screen_gone_returns_null_so_the_window_is_centred() {
    // Saved on the external monitor, which is not connected today.
    let saved = at(3500, 50, 1200.0, 800.0, WindowMode::Normal);
    assert_eq!(None, saved.fit(&[laptop()], 1100.0, 700.0));
}

#[test]
fn too_big_for_its_screen_is_shrunk_and_moved_in() {
    // 1920×1080 px at scaling 1 = 1920×1080 logical pixels; a 2400×1400 window does not fit.
    let saved = at(3500, 100, 2400.0, 1400.0, WindowMode::Normal);
    let fitted = saved.fit(&[laptop(), monitor()], 1100.0, 700.0).unwrap();

    assert_eq!((1920.0, 1080.0), (fitted.width, fitted.height));
    assert_eq!((3420, 0), (fitted.x, fitted.y));
}

#[test]
fn hanging_off_the_right_edge_is_moved_in() {
    // Laptop: 1710×1070 logical pixels. Window 1400 wide at x = 1000 px (500 logical) ends past the edge.
    let fitted = at(1000, 100, 1400.0, 860.0, WindowMode::Normal).fit(&[laptop()], 1100.0, 700.0).unwrap();
    assert_eq!(3420 - 1400 * 2, fitted.x);
}

#[test]
fn never_smaller_than_the_minimum() {
    let fitted = at(100, 100, 300.0, 200.0, WindowMode::Normal).fit(&[laptop()], 1100.0, 700.0).unwrap();
    assert_eq!((1100.0, 700.0), (fitted.width, fitted.height));
}

// ── Display windows: found again by the screen's name ──

#[test]
fn screen_found_by_name_after_the_arrangement_changed() {
    // Saved with the projector right of the laptop; today it is arranged left of it (x = -1920).
    let saved = on("Epson Projector", 3420, at(3420 + 100, 50, 1200.0, 700.0, WindowMode::FullScreen));
    let moved_projector = ScreenArea { x: -1920, ..projector() };

    let fitted = saved.fit(&[laptop(), moved_projector], 400.0, 300.0).unwrap();

    assert_eq!((-1920 + 100, 50), (fitted.x, fitted.y));
    assert_eq!(WindowMode::FullScreen, fitted.mode);
}

#[test]
fn named_screen_gone_but_another_screen_at_that_spot_is_used() {
    // A different monitor plugged in where the projector was.
    let saved = on("Epson Projector", 3420, at(3420 + 100, 50, 1200.0, 700.0, WindowMode::Maximized));
    let other_tv = ScreenArea { name: Some("LG TV".to_owned()), ..projector() };

    assert!(saved.fit(&[laptop(), other_tv], 400.0, 300.0).is_some());
}

#[test]
fn named_screen_gone_nothing_there_returns_null() {
    let saved = on("Epson Projector", 3420, at(3420 + 100, 50, 1200.0, 700.0, WindowMode::FullScreen));
    assert_eq!(None, saved.fit(&[laptop()], 400.0, 300.0));
}

#[test]
fn two_screens_with_the_same_name_the_position_decides() {
    // Two identical TVs: the one at the saved position wins.
    let tv_a = screen(3420, 1920, 1080, 1.0, Some("LG TV"));
    let tv_b = screen(5340, 1920, 1080, 1.0, Some("LG TV"));
    let saved = on("LG TV", 5340, at(5340 + 10, 10, 1000.0, 600.0, WindowMode::Normal));

    assert_eq!(5350, saved.fit(&[laptop(), tv_a, tv_b], 400.0, 300.0).unwrap().x);
}
