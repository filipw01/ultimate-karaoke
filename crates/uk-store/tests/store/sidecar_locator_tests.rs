//! C#: `SidecarLocatorTests.cs`.

use std::env::consts::EXE_SUFFIX;
use std::fs;

use uk_store::{AppPaths, SidecarLocator};

use crate::{temp_dir, write};

fn exe(name: &str) -> String {
    format!("{name}{EXE_SUFFIX}")
}

#[test]
fn find_folder_build_is_found() {
    let dir = temp_dir();
    let expected = write(dir.path().join("yt-dlp").join(exe("yt-dlp")), "");

    assert_eq!(Some(expected), SidecarLocator::in_folders([dir.path().into()]).find("yt-dlp"));
}

#[test]
fn find_folder_without_executable_falls_through_to_next_dir() {
    let dir = temp_dir();
    let (a, b) = (dir.path().join("a"), dir.path().join("b"));
    fs::create_dir_all(a.join("yt-dlp").join("_internal")).unwrap();
    let expected = write(b.join("yt-dlp").join(exe("yt-dlp")), "");

    assert_eq!(Some(expected), SidecarLocator::in_folders([a, b]).find("yt-dlp"));
}

#[test]
fn find_single_file_is_found() {
    let dir = temp_dir();
    let expected = write(dir.path().join(exe("ffmpeg")), "");

    assert_eq!(Some(expected), SidecarLocator::in_folders([dir.path().into()]).find("ffmpeg"));
}

// Not from C#.
#[test]
fn updated_copy_in_the_data_folder_comes_first_and_unknown_programs_are_not_found() {
    let dir = temp_dir();
    let paths = AppPaths::below(dir.path()).unwrap();
    let expected = write(paths.sidecars().join(exe("cloudflared")), "");

    let sidecars = SidecarLocator::new(&paths);

    assert_eq!(Some(expected), sidecars.cloudflared());
    assert_eq!(None, sidecars.find("no-such-program-anywhere"));
}

// Not from C#.
#[test]
fn the_javascript_runtime_is_the_apps_own_or_none() {
    let dir = temp_dir();
    let sidecars = SidecarLocator::in_folders([dir.path().into()]);
    // Whether or not this computer has one on its PATH.
    assert_eq!(None, sidecars.js_runtime());

    let expected = write(dir.path().join(exe("qjs")), "");
    assert_eq!(Some(expected), sidecars.js_runtime());
}
