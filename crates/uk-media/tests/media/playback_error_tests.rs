use uk_media::PlaybackError;

const AGE: &str = "ERROR: [youtube] OPXUeeFXc90: Sign in to confirm your age. Use --cookies-from-browser";
const BOT: &str = "ERROR: [youtube] abc: Sign in to confirm you’re not a bot. Use --cookies";
const REMOVED: &str = "ERROR: [youtube] abc: Video unavailable. This video has been removed by the uploader";
const PRIVATE: &str = "ERROR: [youtube] abc: Private video. Sign in if you've been granted access";
const COUNTRY: &str = "ERROR: [youtube] abc: The uploader has not made this video available in your country";
const OFFLINE: &str =
    "ERROR: [youtube] abc: Unable to download webpage: <urlopen error [Errno 8] nodename nor servname provided>";
const NO_FORMAT: &str = "ERROR: [youtube] abc: Requested format is not available. Use --list-formats";
const FORBIDDEN: &str = "ERROR: unable to download video data: HTTP Error 403: Forbidden";

#[test]
fn explain_known_you_tube_errors_gives_plain_reason() {
    for (raw, part) in [
        (AGE, "age-restricted"),
        (BOT, "paused"),
        (REMOVED, "no longer available"),
        (PRIVATE, "private"),
        (COUNTRY, "your country"),
        (OFFLINE, "internet"),
        (NO_FORMAT, "refused"),
        (FORBIDDEN, "refused"),
        ("youtube-dl failed: not found or not enough permissions", "yt-dlp is missing"),
        (
            "no audio or video data played\nmpv[stream] Failed to open https://rr1---sn-n5au-9anz.googlevideo.com/videoplayback?expire=1",
            "refused",
        ),
    ] {
        let error = PlaybackError::explain(raw);
        assert!(error.reason.to_lowercase().contains(part), "{raw}: {}", error.reason);
        assert_eq!(error.details, raw);
    }
}

#[test]
fn explain_unknown_keeps_raw_as_details() {
    let error = PlaybackError::explain("unrecognized file format");
    assert_eq!(error.reason, "The media could not be played.");
    assert_eq!(error.details, "unrecognized file format");
}

#[test]
fn explain_details_are_verbatim() {
    // So that a bug report carries the exact message.
    assert!(PlaybackError::explain(AGE).details.starts_with("ERROR:"));
}

#[test]
fn song_problem_only_when_the_video_itself_fails() {
    // Marked in the library only when it would fail again tomorrow; connection trouble never marks a song.
    for (raw, expected) in [
        (REMOVED, true),
        (PRIVATE, true),
        (AGE, true),
        (COUNTRY, true),
        (BOT, false),
        (OFFLINE, false),
        (FORBIDDEN, false),
        ("no audio or video data played", false),
    ] {
        assert_eq!(PlaybackError::explain(raw).song_problem, expected, "{raw}");
    }
}

#[test]
fn yt_dlp_may_help_only_where_a_newer_yt_dlp_usually_fixes_it() {
    for (raw, expected) in [
        (BOT, false), // a newer yt-dlp does not end the pause
        (FORBIDDEN, true),
        (NO_FORMAT, true),
        ("ERROR: [youtube] abc: Unable to extract nsig function code", true),
        (REMOVED, false),
        (OFFLINE, false),
        (AGE, false),
    ] {
        assert_eq!(PlaybackError::explain(raw).yt_dlp_may_help, expected, "{raw}");
    }
}

#[test]
fn you_tube_paused_for_the_not_a_bot_check() {
    // The app shows this once, not one error dialog per song.
    for (raw, expected) in [
        (BOT, true),
        // `YouTubeResolver` while it waits.
        ("YouTube paused (\"not a bot\" check) — the app waits a few minutes before asking again", true),
        (FORBIDDEN, false),
        ("ERROR: [youtube] abc: Video unavailable", false),
    ] {
        assert_eq!(PlaybackError::explain(raw).youtube_paused, expected, "{raw}");
    }
}

/// The wording of our own reader (`youtube::reader`).
#[test]
fn the_readers_own_messages_are_explained() {
    let refused = PlaybackError::explain("YouTube refused the stream: HTTP error 403 (googlevideo.com)");
    assert!(refused.yt_dlp_may_help && refused.reason.contains("refused"));
    let offline = PlaybackError::explain(
        "no connection to YouTube's stream server, network is unreachable or slow: io: Connection refused",
    );
    assert!(offline.reason.contains("internet") && !offline.yt_dlp_may_help);
    assert!(PlaybackError::explain(uk_media::TOO_SLOW).reason.contains("too long"));
}
