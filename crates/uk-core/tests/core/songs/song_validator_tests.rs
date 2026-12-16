use uk_core::songs::{FileExistence, Song, SongValidation, validate};

struct FakeFiles {
    existing: &'static [&'static str],
    text: &'static str,
}

impl FileExistence for FakeFiles {
    fn exists(&self, path: &str) -> bool {
        self.existing.contains(&path)
    }

    fn read_text(&self, _: &str) -> Option<String> {
        Some(self.text.to_owned())
    }
}

fn files(existing: &'static [&'static str]) -> FakeFiles {
    FakeFiles { existing, text: ": 0 1 0 la\n" }
}

fn song(audio: Option<&str>, video: Option<&str>) -> Song {
    Song {
        id: "s::1".into(),
        source_id: "s".into(),
        title: "T".into(),
        artist: "A".into(),
        bpm: 120.0,
        txt_path: Some("/s/a.txt".into()),
        audio_path: audio.map(str::to_owned),
        video_path: video.map(str::to_owned),
        ..Song::default()
    }
}

fn has_error(validation: &SongValidation, field: &str) -> bool {
    validation.errors.iter().any(|e| e.field == field)
}

#[test]
fn valid_when_audio_exists() {
    let r = validate(&song(Some("/s/a.mp3"), None), &files(&["/s/a.mp3"]));

    assert!(r.is_valid());
    assert!(r.errors.is_empty());
}

#[test]
fn missing_audio_with_video_fallback_patches_audio_out() {
    let r = validate(&song(Some("/s/a.mp3"), Some("/s/v.mp4")), &files(&["/s/v.mp4"]));

    assert!(r.is_valid());
    assert_eq!(None, r.song.audio_path);
    assert_eq!(Some("/s/v.mp4"), r.song.video_path.as_deref());
}

#[test]
fn missing_audio_no_fallback_is_error() {
    let r = validate(&song(Some("/s/a.mp3"), None), &files(&[]));

    assert!(!r.is_valid());
    assert!(has_error(&r, "audioPath"));
}

#[test]
fn missing_video_with_audio_patches_video_out() {
    let r = validate(&song(Some("/s/a.mp3"), Some("/s/v.mp4")), &files(&["/s/a.mp3"]));

    assert!(r.is_valid());
    assert_eq!(None, r.song.video_path);
}

#[test]
fn missing_video_as_sole_source_is_error() {
    let r = validate(&song(None, Some("/s/v.mp4")), &files(&[]));

    assert!(!r.is_valid());
    assert!(has_error(&r, "videoPath"));
}

#[test]
fn youtube_only_needs_no_files() {
    let song = Song { youtube_id: Some("dQw4w9WgXcQ".into()), ..song(None, None) };
    assert!(validate(&song, &files(&[])).is_valid());
}

#[test]
fn no_note_lines_is_error() {
    let files = FakeFiles { text: "#TITLE:x\n", ..files(&["/s/a.mp3"]) };

    assert!(has_error(&validate(&song(Some("/s/a.mp3"), None), &files), "notes"));
}

#[test]
fn invalid_bpm_is_error() {
    let song = Song { bpm: 0.0, ..song(Some("/s/a.mp3"), None) };

    assert!(has_error(&validate(&song, &files(&["/s/a.mp3"])), "bpm"));
}

#[test]
fn missing_cover_is_patched_not_an_error() {
    let song = Song { cover_path: Some("/s/co.jpg".into()), ..song(Some("/s/a.mp3"), None) };
    let r = validate(&song, &files(&["/s/a.mp3"]));

    assert!(r.is_valid());
    assert_eq!(None, r.song.cover_path);
}
