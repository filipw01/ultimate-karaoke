use std::ffi::OsString;
use std::fs;
use std::path::Path;

use tempfile::TempDir;
use uk_songbook::{AudioProbe, ClipInput, PhoneTrack};

fn track(inputs: Vec<ClipInput>) -> PhoneTrack {
    let tag = "x".to_owned();
    PhoneTrack { ffmpeg: "ffmpeg".into(), inputs, duration_sec: 60.0, tag, direct_type: None, on_no_sound: None }
}

fn texts(arguments: Vec<OsString>) -> Vec<String> {
    arguments.into_iter().map(|argument| argument.into_string().unwrap()).collect()
}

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
    let local = |path: &Path| PhoneTrack::local(&root, path);

    assert_eq!(Some(ClipInput::File(file.clone())), local(&file));
    assert_eq!(None, local(&outside));
    assert_eq!(None, local(&root.join("../songs-extra/private.mp3")));
    assert_eq!(None, local(&root.join("missing.mp3")));
    assert_eq!(None, local(Path::new("https://example.org/song.mp3")));
    // Not from C#:
    assert_eq!(Some(ClipInput::File(file)), local(&root.join("Artist/../Artist/song.mp3")));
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

    assert_eq!(None, PhoneTrack::local(&root, &root.join("linked/audio.wav")));
}

#[test]
fn arguments_stems_are_mixed_streams_keep_their_headers_files_only_read_files() {
    let stems = texts(track(vec![ClipInput::File("/s/a.mp3".into()), ClipInput::File("/s/b.mp3".into())]).arguments(0.0));
    let files: Vec<&String> = stems.iter().filter(|argument| argument.starts_with("file:")).collect();
    assert_eq!(["file:/s/a.mp3", "file:/s/b.mp3"], files[..]);
    assert!(stems.iter().any(|argument| argument.contains("amix=inputs=2")));
    assert!(!stems.iter().any(|argument| argument.contains("http")));
    assert!(!stems.contains(&"-ss".to_owned()));

    let headers = vec![("Referer".to_owned(), "x".to_owned())];
    let stream = ClipInput::Stream { url: "https://example.org/a".to_owned(), headers };
    let stream = texts(track(vec![stream]).arguments(12.024));
    assert!(stream.contains(&"Referer: x\r\n".to_owned()));
    assert!(stream.contains(&"https,http,tls,tcp".to_owned()));
    assert_eq!("12.024", stream[stream.iter().position(|argument| argument == "-ss").unwrap() + 1]);
}

#[test]
fn parse_length_and_format_or_nothing() {
    let codec = |words: &str| AudioProbe::parse(words).map(|probe| probe.codec);
    let words = "Input #0, mp3, from 'x':\n  Duration: 00:03:56.04, start: 0.023021, bitrate: 224 kb/s\n  \
                 Stream #0:0: Audio: mp3 (mp3float), 48000 Hz\n";
    let probe = AudioProbe::parse(words).unwrap();
    assert_eq!("mp3", probe.codec);
    assert!((probe.duration_sec - 236.04).abs() < 1e-9);

    let film = "Duration: 00:01:00.00, \n Stream #0:0(und): Video: h264\n Stream #0:1[0x2](und): Audio: aac (LC)";
    assert_eq!(Some("aac".to_owned()), codec(film));
    assert_eq!(None, codec("Duration: N/A\n Stream #0:0: Audio: mp3"));
    // Not from C#:
    assert_eq!(None, codec("Duration: 00:01:00.00, \n Stream #0:0: Video: h264"));
    assert_eq!(None, codec(""));
}

#[test]
fn direct_type_of_only_what_every_phone_plays() {
    for (path, codec, expected) in [
        ("/s/a.mp3", "mp3", Some("audio/mpeg")),
        ("/s/a.M4A", "aac", Some("audio/mp4")),
        ("/s/a.m4a", "alac", None),
        ("/s/a.mp3", "aac", None),
        ("/s/a.ogg", "vorbis", None),
        ("/s/a.mp4", "aac", None),
    ] {
        assert_eq!(expected, PhoneTrack::direct_type_of(Path::new(path), codec), "{path} {codec}");
    }
}
