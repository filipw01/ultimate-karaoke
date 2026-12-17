use std::fs;
use std::path::Path;

use tempfile::TempDir;
use uk_songbook::PhoneAudioSource;

#[test]
fn local_only_accepts_existing_media_inside_the_source() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("songs");
    let folder = root.join("Artist");
    let other = temp.path().join("songs-extra");
    fs::create_dir_all(&folder).unwrap();
    fs::create_dir(&other).unwrap();
    let file = folder.join("song.mp3");
    fs::write(&file, []).unwrap();
    let outside = other.join("private.mp3");
    fs::write(&outside, []).unwrap();
    let local = |path: &Path| PhoneAudioSource::local("ffmpeg", &root, path);

    assert_eq!(Some(file.as_path()), local(&file).unwrap().file());
    assert_eq!(None, local(&outside));
    assert_eq!(None, local(&root.join("../songs-extra/private.mp3")));
    assert_eq!(None, local(&root.join("missing.mp3")));
    assert_eq!(None, local(Path::new("https://example.org/song.mp3")));
    // Not from C#:
    assert_eq!(Some(file.as_path()), local(&root.join("Artist/../Artist/song.mp3")).unwrap().file());
    assert_eq!(None, local(&folder));
}

#[cfg(unix)]
#[test]
fn local_rejects_linked_directories_outside_the_source() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("songs");
    let outside = temp.path().join("private");
    fs::create_dir(&root).unwrap();
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("audio.wav"), []).unwrap();
    std::os::unix::fs::symlink(&outside, root.join("linked")).unwrap();

    assert_eq!(None, PhoneAudioSource::local("ffmpeg", &root, &root.join("linked/audio.wav")));
}
