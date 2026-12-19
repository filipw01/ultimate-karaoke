//! Whole songs for phones: files with a length and ranges, whether sent as they are or encoded on the way.

use uk_core::songbook::phone_mp3::{FRAME_BYTES, FRAME_START, SILENT_FRAME};
use uk_http::reqwest::{Method, Response, StatusCode, header};
use uk_songbook::{AudioProbe, ClipInput, PhoneAudio, PhoneTrack};

use crate::party::Party;
use crate::sounds::{ffmpeg, tone};

const PLAYER: &str = "0123456789abcdef";

fn track(ffmpeg: impl Into<std::path::PathBuf>, duration_sec: f64) -> PhoneTrack {
    PhoneTrack {
        ffmpeg: ffmpeg.into(),
        inputs: vec![ClipInput::File("/s/a.ogg".into())],
        duration_sec,
        tag: "\"tag\"".to_owned(),
        direct_type: None,
        on_no_sound: None,
    }
}

/// An encoder that cannot even start: an answer came without one.
fn no_encoder(duration_sec: f64) -> PhoneTrack {
    track("/no/such/ffmpeg", duration_sec)
}

impl Party {
    fn plays(&self, track: PhoneTrack) {
        *self.app.audio.lock().unwrap() = PhoneAudio::Track(track);
    }

    async fn ask(&self, method: Method, range: Option<&str>, player: &str) -> Response {
        let mut request = self.http.request(method, self.url(&format!("/api/audio?id=a&player={player}")));
        if let Some(range) = range {
            request = request.header(header::RANGE, range);
        }
        request.send().await.unwrap()
    }

    async fn part(&self, range: &str) -> Response {
        self.ask(Method::GET, Some(range), PLAYER).await
    }

    async fn whole(&self) -> Response {
        self.ask(Method::GET, None, PLAYER).await
    }
}

#[tokio::test]
async fn audio_needs_the_pin_and_says_why_there_is_none() {
    let party = Party::with(|document| document.pin_enabled = true).start().await;
    assert_eq!(StatusCode::UNAUTHORIZED, party.status_of("/api/audio?id=a").await);
    assert_eq!(StatusCode::NOT_FOUND, party.status_of("/api/audio?id=a&pin=1234").await);
    *party.app.audio.lock().unwrap() = PhoneAudio::Later;
    let head = party.http.head(party.url("/api/audio?id=a&pin=1234")).send().await.unwrap();
    assert_eq!(StatusCode::SERVICE_UNAVAILABLE, head.status());
}

#[tokio::test]
async fn audio_a_file_every_phone_plays_is_sent_as_it_is() {
    let party = Party::started().await;
    let file = party.folder.path().join("a.mp3");
    let bytes: Vec<u8> = (0..1000).map(|i| i as u8).collect();
    std::fs::write(&file, &bytes).unwrap();
    party.plays(PhoneTrack { inputs: vec![ClipInput::File(file)], direct_type: Some("audio/mpeg"), ..no_encoder(60.0) });

    let whole = party.whole().await;
    assert_eq!("1000", whole.headers()[header::CONTENT_LENGTH]);
    assert_eq!("bytes", whole.headers()[header::ACCEPT_RANGES]);
    assert_eq!("\"tag\"", whole.headers()[header::ETAG]);
    assert_eq!("private, no-store", whole.headers()[header::CACHE_CONTROL]);
    let part = party.part("bytes=800-").await;
    assert_eq!(StatusCode::PARTIAL_CONTENT, part.status());
    assert_eq!(bytes[800..], part.bytes().await.unwrap()[..]);
    assert_eq!(StatusCode::RANGE_NOT_SATISFIABLE, party.part("bytes=1000-").await.status());

    // Not from C#:
    let head = party.ask(Method::HEAD, None, PLAYER).await;
    assert_eq!((StatusCode::OK, "1000"), (head.status(), head.headers()[header::CONTENT_LENGTH].to_str().unwrap()));
    for (tag, status) in [("\"tag\"", StatusCode::PARTIAL_CONTENT), ("\"before\"", StatusCode::OK)] {
        let asked = party.http.get(party.url("/api/audio?id=a")).header(header::RANGE, "bytes=1-2");
        assert_eq!(status, asked.header(header::IF_RANGE, tag).send().await.unwrap().status(), "{tag}");
    }
}

#[tokio::test]
async fn audio_encoded_length_probe_and_wrong_range_without_an_encoder() {
    let party = Party::started().await;
    party.plays(no_encoder(240.0));

    let head = party.ask(Method::HEAD, None, PLAYER).await;
    assert_eq!(StatusCode::OK, head.status());
    assert_eq!("3840000", head.headers()[header::CONTENT_LENGTH]);

    let probe = party.part("bytes=0-1").await;
    assert_eq!(StatusCode::PARTIAL_CONTENT, probe.status());
    assert_eq!("bytes 0-1/3840000", probe.headers()[header::CONTENT_RANGE]);
    assert_eq!([0xFF, 0xFB], probe.bytes().await.unwrap()[..]);

    let past = party.part("bytes=3840000-").await;
    assert_eq!(StatusCode::RANGE_NOT_SATISFIABLE, past.status());
    assert_eq!("bytes */3840000", past.headers()[header::CONTENT_RANGE]);
}

#[cfg(unix)]
mod with_a_stand_in {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use super::*;

    /// Five hours: far more than is encoded ahead, so each encoder runs until it is stopped.
    async fn endless() -> Party {
        let party = Party::started().await;
        party.plays(track(party.program("ffmpeg", "ffmpeg-endless.sh"), 18_000.0));
        party
    }

    fn running(party: &Party) -> usize {
        let pids = std::fs::read_to_string(party.folder.path().join("pids")).unwrap_or_default();
        let runs = |pid: &&str| std::process::Command::new("kill").args(["-0", pid]).output().unwrap().status.success();
        pids.lines().filter(runs).count()
    }

    #[tokio::test]
    async fn audio_a_jump_stops_the_players_encoder_before_it_not_another_phones() {
        let party = endless().await;
        let mut open = vec![party.ask(Method::GET, None, "fedcba9876543210").await];
        // Every connection stays open, as behind a tunnel that does not pass on a hang-up. More jumps than places.
        for i in 1..=16 {
            let range = format!("bytes={}-", i * 1_000_000);
            let jump = tokio::time::timeout(Duration::from_secs(10), party.part(&range));
            open.push(jump.await.unwrap());
        }

        assert!(open.iter().all(|response| response.status().is_success()));
        party.until("two encoders are left", || running(&party) == 2).await;

        drop(open);
        party.until("no encoder is left", || running(&party) == 0).await;
    }

    #[tokio::test]
    async fn audio_no_sound_at_all_is_an_error_and_the_address_is_forgotten() {
        let party = Party::started().await;
        let forgotten = Arc::new(AtomicUsize::new(0));
        let stream = ClipInput::Stream { url: "https://example.org/a".to_owned(), headers: Vec::new() };
        let on_no_sound = {
            let forgotten = forgotten.clone();
            move || _ = forgotten.fetch_add(1, Ordering::Relaxed)
        };
        party.plays(PhoneTrack {
            inputs: vec![stream],
            on_no_sound: Some(Arc::new(on_no_sound)),
            ..track("/usr/bin/true", 60.0)
        });

        assert_eq!(StatusCode::SERVICE_UNAVAILABLE, party.whole().await.status());
        assert_eq!(StatusCode::SERVICE_UNAVAILABLE, party.part("bytes=480000-").await.status());
        assert_eq!(2, forgotten.load(Ordering::Relaxed));
    }

    /// Not from C#.
    #[tokio::test]
    async fn stopping_the_songbook_ends_what_phones_listen_to() {
        let party = endless().await;
        let mut response = party.whole().await;
        response.chunk().await.unwrap();

        let started = std::time::Instant::now();
        party.songbook.stop().await;

        assert!(started.elapsed().as_secs() < 8, "it does not wait for the end of the song");
        party.until("no encoder is left", || running(&party) == 0).await;
    }

    /// Not from C#.
    #[tokio::test]
    async fn a_ninth_song_waits_for_a_free_place() {
        let party = endless().await;
        let mut listening = Vec::new();
        for i in 0..8 {
            listening.push(party.ask(Method::GET, None, &format!("listener{i}")).await);
        }
        let ninth = party.ask(Method::GET, None, "listener8");
        tokio::pin!(ninth);
        assert!(tokio::time::timeout(Duration::from_millis(200), &mut ninth).await.is_err());

        listening.pop();

        assert_eq!(StatusCode::OK, ninth.await.status());
    }
}

// --- With the real ffmpeg ---

#[tokio::test]
async fn audio_real_ffmpeg_every_range_is_whole_frames_of_the_promised_length() {
    let Some(ffmpeg) = ffmpeg() else { return };
    let party = Party::started().await;
    let wav = party.folder.path().join("tone.wav");
    tone(&wav, 440.0, 10);
    let input = ClipInput::File(wav);
    let probe = AudioProbe::of(&ffmpeg, &input).await.unwrap();
    assert!((probe.duration_sec - 10.0).abs() < 0.05, "{probe:?}");
    // Said to be 12 s: the last two are filled with silence.
    party.plays(PhoneTrack { inputs: vec![input], ..track(&ffmpeg, 12.0) });

    let whole = party.whole().await.bytes().await.unwrap();
    // 5 s and 10 bytes in
    let part = party.part("bytes=80010-").await.bytes().await.unwrap();

    assert_eq!(192_000, whole.len());
    assert_eq!(192_000 - 80_010, part.len());
    let frame = FRAME_BYTES as usize;
    assert!(whole.chunks(frame).all(|frame| frame.starts_with(&FRAME_START)));
    // 80 010 is 138 bytes into frame 208: the next one starts 246 bytes on.
    assert_eq!(FRAME_START, part[246..249]);
    assert_eq!(SILENT_FRAME, whole[192_000 - frame..]);
    assert_eq!(SILENT_FRAME, part[part.len() - frame..]);
    let missing = ClipInput::File(party.folder.path().join("none.wav"));
    assert_eq!(None, AudioProbe::of(&ffmpeg, &missing).await);
}
