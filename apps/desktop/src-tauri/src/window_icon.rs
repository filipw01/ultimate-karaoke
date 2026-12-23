//! The window's icon in the sizes a desktop asks for. Tauri gives a window one picture, and what a title bar makes of the big
//! one is a smudge. Windows takes the sizes out of `icon.ico` itself; under Wayland a desktop takes them from its icon theme,
//! where `tools/install-local.sh` puts them.

#[cfg(target_os = "linux")]
pub fn set(window: &tauri::WebviewWindow) {
    use gtk::prelude::GtkWindowExt;

    let window = window.gtk_window().map_err(|e| e.to_string());
    match window.and_then(|window| Ok((window, pictures()?))) {
        Ok((window, pictures)) => window.set_icon_list(&pictures),
        Err(e) => log::warn!("The window keeps its one icon: {e}"),
    }
}

#[cfg(not(target_os = "linux"))]
pub fn set(_window: &tauri::WebviewWindow) {}

#[cfg(target_os = "linux")]
fn pictures() -> Result<Vec<gtk::gdk_pixbuf::Pixbuf>, String> {
    macro_rules! drawn {
        ($($size:literal)*) => { [$(&include_bytes!(concat!("../icons/icon-", $size, ".png"))[..]),*] };
    }
    let drawn = drawn!(16 24 32 48 64 128 256);
    drawn.into_iter().map(|png| gtk::gdk_pixbuf::Pixbuf::from_read(png).map_err(|e| e.to_string())).collect()
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    #[test]
    fn every_size_is_there() {
        let sizes: Vec<_> = super::pictures().unwrap().iter().map(|picture| (picture.width(), picture.height())).collect();
        assert_eq!([16, 24, 32, 48, 64, 128, 256].map(|size| (size, size)).to_vec(), sizes);
    }
}
