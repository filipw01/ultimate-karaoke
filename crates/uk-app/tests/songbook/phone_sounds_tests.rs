//! Not from C#: `PhonePreviewService` has no tests there. `programs/ffmpeg.sh` stands in for ffmpeg.

use std::path::Path;

use uk_http::reqwest::StatusCode;

use crate::app::{App, USDB, ids};

async fn app() -> App {
    let app = App::started_with(|folder| {
        // A link, as a file just written may still be "busy"
        let program = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/songbook/programs/ffmpeg.sh");
        std::os::unix::fs::symlink(program, folder.join("ffmpeg")).unwrap();
    });
    app.await
}

impl App {
    /// How often ffmpeg was asked to "look" or for a "clip".
    fn asked(&self, what: &str) -> usize {
        let asked = std::fs::read_to_string(self.folder.path().join("asked")).unwrap_or_default();
        asked.lines().filter(|line| *line == what).count()
    }

    fn arguments_of_the_clip(&self) -> String {
        std::fs::read_to_string(self.folder.path().join("clip")).unwrap().replace('\n', " ")
    }

    async fn preview_of(&self, song_id: &str) -> StatusCode {
        self.status_of(&format!("/api/preview?id={song_id}")).await
    }

    async fn sound_of(&self, song_id: &str) -> StatusCode {
        self.status_of(&format!("/api/audio?id={song_id}")).await
    }
}

#[tokio::test]
async fn a_phone_plays_the_songs_file() {
    let app = app().await;
    assert_eq!(StatusCode::NOT_FOUND, app.sound_of("abba").await, "its file is gone");

    std::fs::write(app.song_file("abba.mp3"), "the file").unwrap();
    assert_eq!((StatusCode::OK, "the file".to_owned()), app.get("/api/audio?id=abba").await, "as every phone plays it");
    assert_eq!(StatusCode::OK, app.sound_of("abba").await);
    assert_eq!(1, app.asked("look"), "known from the first time");

    app.host.party(|party| party.marks.broken = ids(&["abba"]));
    app.service.marks_changed();
    assert_eq!(StatusCode::NOT_FOUND, app.sound_of("abba").await, "guests do not get this song");
    assert_eq!(StatusCode::NOT_FOUND, app.preview_of("abba").await);
}

#[tokio::test]
async fn a_usdb_songs_text_names_the_video() {
    let app = app().await;
    let (status, arguments) = app.get(&format!("/api/audio?id={USDB}")).await;
    assert_eq!(StatusCode::OK, status);
    let arguments: Vec<&str> = arguments.lines().collect();
    assert!(arguments.windows(2).any(|pair| pair == ["-i", "https://example.org/vid007mt005"]), "{arguments:?}");
    assert!(arguments.windows(2).any(|pair| pair == ["-user_agent", "test"]), "{arguments:?}");

    assert_eq!(StatusCode::OK, app.preview_of(USDB).await);
    assert_eq!(1, app.host.youtube.lookup_count(), "one lookup for both");
}

#[tokio::test]
async fn phones_that_want_the_same_preview_wait_for_it_together() {
    let app = app().await;
    std::fs::write(app.song_file("abba.mp3"), "the file").unwrap();

    let statuses = tokio::join!(app.preview_of("abba"), app.preview_of("abba"), app.preview_of("abba"));

    assert_eq!((StatusCode::OK, StatusCode::OK, StatusCode::OK), statuses);
    assert_eq!(StatusCode::OK, app.preview_of("abba").await);
    assert_eq!(1, app.asked("clip"), "made once and kept");
    assert!(app.arguments_of_the_clip().contains("-ss 12.5 -i file:"), "{}", app.arguments_of_the_clip());

    std::fs::write(app.song_file("abba.mp3"), "another file").unwrap();
    assert_eq!(StatusCode::OK, app.preview_of("abba").await);
    assert_eq!(2, app.asked("clip"), "a changed file gets a new clip");
}

#[tokio::test]
async fn a_song_without_a_preview_is_asked_for_again_when_the_library_changes() {
    let app = app().await;
    assert_eq!(StatusCode::NOT_FOUND, app.preview_of("abba").await);
    std::fs::write(app.song_file("abba.mp3"), "the file").unwrap();
    assert_eq!(StatusCode::NOT_FOUND, app.preview_of("abba").await);

    app.service.library_changed();

    assert_eq!(StatusCode::OK, app.preview_of("abba").await);
}

#[tokio::test]
async fn files_outside_the_songs_folder_are_never_sent() {
    let app = app().await;
    let private = app.folder.path().join("private.mp3");
    std::fs::write(&private, "private").unwrap();
    std::os::unix::fs::symlink(&private, app.song_file("abba.mp3")).unwrap();

    assert_eq!(StatusCode::NOT_FOUND, app.sound_of("abba").await);
    assert_eq!(StatusCode::NOT_FOUND, app.preview_of("abba").await);
}

#[tokio::test]
async fn a_song_for_the_stage_goes_first_to_youtube() {
    let app = app().await;
    app.host.party(|party| party.loading = true);
    assert_eq!(StatusCode::SERVICE_UNAVAILABLE, app.preview_of(USDB).await);
    assert_eq!(StatusCode::SERVICE_UNAVAILABLE, app.sound_of(USDB).await);
    assert_eq!(0, app.host.youtube.lookup_count());

    app.host.party(|party| party.loading = false);
    assert_eq!(StatusCode::OK, app.preview_of(USDB).await);

    app.host.party(|party| party.loading = true);
    assert_eq!(StatusCode::OK, app.sound_of(USDB).await, "its address is known already");
}

#[tokio::test]
async fn phones_hear_whether_a_video_is_gone_or_youtube_wants_a_break() {
    let app = app().await;
    let fails = |error| *app.host.youtube_error.lock().unwrap() = error;
    fails(Some("[youtube] vid007: Sign in to confirm you're not a bot"));
    assert_eq!(StatusCode::SERVICE_UNAVAILABLE, app.preview_of(USDB).await);
    assert_eq!(StatusCode::SERVICE_UNAVAILABLE, app.preview_of(USDB).await);
    assert_eq!(1, app.host.youtube.lookup_count(), "nobody asks during the break");

    let app = self::app().await;
    *app.host.youtube_error.lock().unwrap() = Some("[youtube] vid007: Video unavailable");
    assert_eq!(StatusCode::NOT_FOUND, app.preview_of(USDB).await);
    assert_eq!(StatusCode::NOT_FOUND, app.preview_of(USDB).await);
    assert_eq!(1, app.host.youtube.lookup_count());
}

/// Ten at once, then one every 90 seconds.
#[tokio::test]
async fn phones_cause_only_a_few_lookups() {
    let app = app().await;
    *app.host.youtube_error.lock().unwrap() = Some("Unable to download webpage");
    for _ in 0..12 {
        assert_eq!(StatusCode::SERVICE_UNAVAILABLE, app.preview_of(USDB).await);
    }
    assert_eq!(10, app.host.youtube.lookup_count());
}

#[tokio::test]
async fn the_chorus_is_where_the_preview_starts() {
    let app = app().await;
    let chorus = async |id: &str| app.json(&format!("/api/chorus?id={id}")).await["sec"].clone();
    assert_eq!(serde_json::json!(null), chorus("abba").await, "there is no sound to jump in");
    std::fs::write(app.song_file("abba.mp3"), "the file").unwrap();
    app.service.library_changed();
    assert_eq!(serde_json::json!(12.5), chorus("abba").await);
}
