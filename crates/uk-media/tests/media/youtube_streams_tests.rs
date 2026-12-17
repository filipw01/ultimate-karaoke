use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use uk_media::youtube::streams::{parse, pick, pick_clip_audio};
use uk_media::youtube::{YouTubeFormat, YouTubeInfo, YouTubeResolver, YtDlpAnswer};
use uk_media::{Cancel, MediaError};

const HOUR: Duration = Duration::from_secs(3600);
const MINUTE: Duration = Duration::from_secs(60);

/// 2026-11-22 20:00 UTC.
fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_795_377_600)
}

/// The shape of `yt-dlp -J` (only the fields the app reads), with the kinds of formats a real lookup lists.
fn json(with_avc1: bool, with_separate_audio: bool) -> String {
    let expire = (now() + 6 * HOUR).duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs();
    let url = |itag: u32| format!("https://rr1.googlevideo.com/videoplayback?expire={expire}&itag={itag}");
    let https =
        |itag: u32, rest: &str| format!(r#"{{ "format_id": "{itag}", "protocol": "https", "url": "{}", {rest} }}"#, url(itag));
    let mut formats = vec![
        r#"{ "format_id": "sb0", "protocol": "mhtml", "ext": "mhtml", "url": "https://i.ytimg.com/sb", "vcodec": "none", "acodec": "none", "height": 180 }"#.to_owned(),
        r#"{ "format_id": "233", "protocol": "m3u8_native", "url": "https://manifest/233", "vcodec": "none", "acodec": "mp4a.40.5" }"#.to_owned(),
    ];
    if with_separate_audio {
        formats.push(https(140, r#""vcodec": "none", "acodec": "mp4a.40.2", "abr": 129.5, "tbr": 129.5, "http_headers": { "User-Agent": "UA/1.0 (X, like Y)", "Accept": "a,b" }"#));
        formats.push(https(251, r#""vcodec": "none", "acodec": "opus", "abr": 137.2, "tbr": 137.2"#));
    }
    formats.push(https(18, r#""vcodec": "avc1.42001E", "acodec": "mp4a.40.2", "height": 360, "tbr": 500"#));
    if with_avc1 {
        formats.push(https(134, r#""vcodec": "avc1.4D401E", "acodec": "none", "height": 360, "tbr": 202"#));
        formats.push(https(136, r#""vcodec": "avc1.4D401F", "acodec": "none", "height": 720, "tbr": 1200"#));
        formats.push(https(137, r#""vcodec": "avc1.640028", "acodec": "none", "height": 1080, "tbr": 2500"#));
    }
    formats.push(https(247, r#""vcodec": "vp9", "acodec": "none", "height": 720, "tbr": 900"#));
    formats.push(r#"{ "format_id": "230", "protocol": "m3u8_native", "url": "https://manifest/230", "vcodec": "avc1.4D401F", "acodec": "none", "height": 720, "tbr": 1400 }"#.to_owned());
    format!(r#"{{ "id": "abc", "formats": [{}] }}"#, formats.join(","))
}

fn info() -> YouTubeInfo {
    parse("abc", &json(true, true), now()).unwrap()
}

fn picked(info: &YouTubeInfo, video: bool, audio: bool) -> (&str, &str) {
    let picked = pick(info, video, audio, 720).unwrap();
    let id = |f: Option<&YouTubeFormat>| f.map_or("-", |f| info.formats.iter().find(|g| *g == f).unwrap().id.as_str());
    (id(picked.video), id(picked.audio))
}

#[test]
fn parse_keeps_only_direct_streams() {
    // Picture strips (mhtml) and HLS playlists (m3u8) are not what the player gets.
    let ids: Vec<_> = info().formats.iter().map(|f| f.id.clone()).collect();
    assert_eq!(ids, ["140", "251", "18", "134", "136", "137", "247"]);
}

#[test]
fn pick_video_and_audio_avc1_up_to_the_height_plus_the_best_audio() {
    assert_eq!(picked(&info(), true, true), ("136", "251"));
}

#[test]
fn pick_no_avc1_takes_another_codec() {
    assert_eq!(picked(&parse("abc", &json(false, true), now()).unwrap(), true, true).0, "247");
}

#[test]
fn pick_no_separate_audio_takes_a_format_with_both() {
    assert_eq!(picked(&parse("abc", &json(true, false), now()).unwrap(), true, true), ("18", "-"));
}

#[test]
fn pick_audio_only_and_video_only() {
    assert_eq!(picked(&info(), false, true), ("-", "251"));
    assert_eq!(picked(&info(), true, false), ("136", "-"));
}

#[test]
fn pick_nothing_fits() {
    let info = YouTubeInfo { formats: vec![], ..info() };
    assert!(pick(&info, true, true, 720).is_none());
}

#[test]
fn parse_kept_until_shortly_before_the_addresses_expire() {
    // Addresses work for about 6 h; the lookup is kept until 15 minutes before that.
    assert_eq!(info().expires, now() + 6 * HOUR - 15 * MINUTE);
}

#[test]
fn headers_from_the_chosen_format() {
    let info = info();
    let m4a = &info.formats[0];
    assert!(m4a.headers.contains(&("User-Agent".into(), "UA/1.0 (X, like Y)".into())));
    assert!(pick(&info, false, true, 720).unwrap().audio.unwrap().headers.is_empty());
}

// ── One lookup per song, shared by preview, game and repeats ────────────────

struct FakeYtDlp {
    runs: AtomicU32,
    error: Mutex<Option<String>>,
    /// Held by a test that wants a lookup to take a while.
    gate: Mutex<()>,
    arguments: Mutex<Vec<String>>,
    now: Mutex<SystemTime>,
}

fn fake(error: Option<&str>) -> (Arc<FakeYtDlp>, YouTubeResolver) {
    let yt = Arc::new(FakeYtDlp {
        runs: AtomicU32::new(0),
        error: Mutex::new(error.map(Into::into)),
        gate: Mutex::default(),
        arguments: Mutex::default(),
        now: Mutex::new(now()),
    });
    let (run, clock) = (yt.clone(), yt.clone());
    let run = move |arguments: &[String]| {
        run.runs.fetch_add(1, SeqCst);
        *run.arguments.lock().unwrap() = arguments.to_vec();
        let _gate = run.gate.lock().unwrap();
        Ok(match &*run.error.lock().unwrap() {
            Some(error) => YtDlpAnswer { success: false, stderr: format!("WARNING: x\n{error}"), ..Default::default() },
            None => YtDlpAnswer { success: true, stdout: json(true, true), ..Default::default() },
        })
    };
    let resolver = YouTubeResolver::with(Arc::new(run), move || *clock.now.lock().unwrap());
    (yt, resolver)
}

fn ask(resolver: &YouTubeResolver, id: &str) -> Result<Arc<YouTubeInfo>, MediaError> {
    resolver.resolve(id, &Cancel::default())
}

#[test]
fn second_lookup_of_the_same_song_is_served_from_the_cache() {
    let (yt, resolver) = fake(None);
    ask(&resolver, "abc").unwrap();
    ask(&resolver, "abc").unwrap();
    assert_eq!(yt.runs.load(SeqCst), 1);
}

#[test]
fn an_answer_is_there_until_it_expires_or_is_forgotten() {
    let (yt, resolver) = fake(None);
    assert!(!resolver.has_answer("abc"));
    ask(&resolver, "abc").unwrap();
    assert!(resolver.has_answer("abc") && !resolver.has_answer("other"));
    *yt.now.lock().unwrap() = now() + 6 * HOUR;
    assert!(!resolver.has_answer("abc"));
    *yt.now.lock().unwrap() = now();
    resolver.forget("abc");
    assert!(!resolver.has_answer("abc"));
    let (_, failing) = fake(Some("ERROR: gone"));
    ask(&failing, "abc").unwrap_err();
    assert!(!failing.has_answer("abc"));
    assert_eq!(yt.runs.load(SeqCst), 1, "it never asks");
}

#[test]
fn expired_or_forgotten_is_looked_up_again() {
    let (yt, resolver) = fake(None);
    ask(&resolver, "abc").unwrap();
    *yt.now.lock().unwrap() = now() + 6 * HOUR;
    ask(&resolver, "abc").unwrap();
    resolver.forget("abc"); // YouTube refused a kept address (the router got a new IP)
    ask(&resolver, "abc").unwrap();
    assert_eq!(yt.runs.load(SeqCst), 3);
}

#[test]
fn preview_and_game_at_the_same_time_share_one_lookup() {
    let (yt, resolver) = fake(None);
    let gate = yt.gate.lock().unwrap();
    std::thread::scope(|scope| {
        let both = [(); 2].map(|()| scope.spawn(|| ask(&resolver, "abc")));
        std::thread::sleep(Duration::from_millis(100));
        drop(gate);
        for one in both {
            one.join().unwrap().unwrap();
        }
    });
    assert_eq!(yt.runs.load(SeqCst), 1);
}

#[test]
fn giving_up_does_not_wait_and_the_lookup_is_kept() {
    let (yt, resolver) = fake(None);
    let gate = yt.gate.lock().unwrap();
    let cancel = Cancel::default();
    std::thread::scope(|scope| {
        let waiting = scope.spawn(|| resolver.resolve("abc", &cancel));
        crate::wait_until("the lookup runs", || yt.runs.load(SeqCst) == 1);
        cancel.cancel();
        assert_eq!(waiting.join().unwrap(), Err(MediaError::Cancelled));
    });
    drop(gate);
    ask(&resolver, "abc").unwrap();
    assert_eq!(yt.runs.load(SeqCst), 1);
}

#[test]
fn forgetting_the_same_refused_answer_twice_costs_one_lookup() {
    let (yt, resolver) = fake(None);
    let refused = ask(&resolver, "abc").unwrap();
    resolver.forget_answer(&refused);
    ask(&resolver, "abc").unwrap();
    resolver.forget_answer(&refused); // the other stream of the same video
    ask(&resolver, "abc").unwrap();
    assert_eq!(yt.runs.load(SeqCst), 2);
}

#[test]
fn failed_lookup_says_why_and_is_not_kept() {
    let (yt, resolver) = fake(Some("ERROR: [youtube] abc: Unable to download webpage"));
    let error = ask(&resolver, "abc").unwrap_err().to_string();
    assert!(error.starts_with("ERROR: [youtube] abc: Unable to download webpage"), "{error}");
    ask(&resolver, "abc").unwrap_err();
    assert_eq!(yt.runs.load(SeqCst), 2);
}

// ── The sound for a phone's preview ──

fn clip_audio(formats: &[(&str, &str, Option<u32>, f64)]) -> Option<String> {
    let formats = formats.iter().map(|(id, carries, height, bitrate)| YouTubeFormat {
        id: (*id).to_owned(),
        url: format!("https://example.org/{id}"),
        height: *height,
        video_codec: carries.contains("video").then(|| "avc1".to_owned()),
        audio_codec: carries.contains("audio").then(|| "opus".to_owned()),
        bitrate: *bitrate,
        headers: vec![],
    });
    let info = YouTubeInfo { video_id: "abc".into(), formats: formats.collect(), expires: now() };
    pick_clip_audio(&info).map(|f| f.id.clone())
}

#[test]
fn clip_audio_the_smallest_audio_stream_that_sounds_good() {
    let sound = |id, bitrate| (id, "audio", None, bitrate);
    let all = [sound("139", 48.8), sound("249", 46.2), sound("250", 61.1), sound("140", 129.5), sound("251", 128.9)];
    assert_eq!(clip_audio(&all).as_deref(), Some("250"));
}

#[test]
fn clip_audio_only_small_streams_the_best_of_them() {
    assert_eq!(clip_audio(&[("139", "audio", None, 48.8), ("249", "audio", None, 46.2)]).as_deref(), Some("139"));
}

#[test]
fn clip_audio_no_audio_only_stream_the_smallest_with_sound() {
    let both = "video and audio";
    let all = [("22", both, Some(720), 400.0), ("134", "video", Some(360), 100.0), ("18", both, Some(360), 500.0)];
    assert_eq!(clip_audio(&all).as_deref(), Some("18"));
    assert_eq!(clip_audio(&[]), None);
}

// ── YouTube's "not a bot" pause: wait instead of asking again with every song ──

#[test]
fn not_a_bot_no_more_lookups_for_a_while_then_tries_again() {
    let (yt, resolver) = fake(Some("ERROR: [youtube] abc: Sign in to confirm you're not a bot"));
    ask(&resolver, "abc").unwrap_err();
    *yt.now.lock().unwrap() = now() + 4 * MINUTE;
    let waiting = ask(&resolver, "other").unwrap_err().to_string();
    assert_eq!(yt.runs.load(SeqCst), 1, "another song is not asked for");
    assert!(waiting.contains("not a bot"), "explained as the same pause: {waiting}");
    assert!(resolver.is_paused());

    *yt.now.lock().unwrap() = now() + 5 * MINUTE;
    *yt.error.lock().unwrap() = None;
    ask(&resolver, "other").unwrap();
    assert_eq!(yt.runs.load(SeqCst), 2);
    assert!(!resolver.is_paused());
}

/// Not from C#, where also a song whose streams are known waits.
#[test]
fn a_kept_answer_is_given_during_the_pause() {
    let (yt, resolver) = fake(None);
    ask(&resolver, "abc").unwrap();
    *yt.error.lock().unwrap() = Some("ERROR: [youtube] other: Sign in to confirm you're not a bot".into());
    ask(&resolver, "other").unwrap_err();
    assert!(resolver.is_paused() && resolver.has_answer("abc"));
    ask(&resolver, "abc").unwrap();
    assert_eq!(yt.runs.load(SeqCst), 2, "nothing was asked for it");
}

#[test]
fn other_failures_do_not_pause() {
    let (yt, resolver) = fake(Some("ERROR: [youtube] abc: Video unavailable"));
    ask(&resolver, "abc").unwrap_err();
    ask(&resolver, "other").unwrap_err();
    assert_eq!(yt.runs.load(SeqCst), 2);
}

#[test]
fn arguments_as_the_player_uses_them() {
    let (yt, resolver) = fake(None);
    ask(&resolver, "abc").unwrap();
    assert_eq!(
        *yt.arguments.lock().unwrap(),
        ["-J", "--no-playlist", "--no-js-runtimes", "-f", "bv*+ba/b/ba/bv*", "https://www.youtube.com/watch?v=abc"]
    );
}
