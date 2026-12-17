use uk_core::songs::Song;
use uk_media::{MediaPlan, MediaSource, SongMedia, StaticBackground, VideoGapMode, resolve};

const MP3: &str = "/songs/a/song.mp3";
const MP4: &str = "/songs/a/video.mp4";
const YT: &str = "dQw4w9WgXcQ";

fn plan(song: SongMedia) -> MediaPlan {
    resolve(&song, 720).unwrap()
}

#[test]
fn resolve_mp3_and_background_image_is_case1_with_static_image() {
    let plan = plan(SongMedia { audio_path: Some(MP3.into()), background_path: Some("/bg.jpg".into()), ..Default::default() });

    assert_eq!(plan.case, 1);
    assert_eq!(plan.visual, None);
    assert!(!plan.audio_role_has_video());
    assert_eq!(plan.background, StaticBackground::Image);
    assert_eq!(plan.gap_mode, VideoGapMode::None);
}

#[test]
fn resolve_mp3_and_local_video_is_case2_with_muted_visual_offset_by_gap() {
    let plan =
        plan(SongMedia { audio_path: Some(MP3.into()), video_path: Some(MP4.into()), video_gap_sec: 19.5, ..Default::default() });

    assert_eq!(plan.case, 2);
    assert!(!plan.audio.options.video);
    let visual = plan.visual.as_ref().unwrap();
    assert!(!visual.options.audio);
    assert_eq!(visual.options.start_sec, 19.5);
    assert_eq!(plan.gap_mode, VideoGapMode::OffsetVisual);
    assert_eq!(plan.audio_origin_sec(), 0.0);
}

#[test]
fn resolve_mp3_and_you_tube_is_case3_with_video_only_you_tube() {
    let plan = plan(SongMedia { audio_path: Some(MP3.into()), youtube_id: Some(YT.into()), ..Default::default() });

    assert_eq!(plan.case, 3);
    assert!(matches!(plan.audio.source, MediaSource::LocalFile(_)));
    let visual = plan.visual.unwrap();
    assert_eq!(visual.source, MediaSource::YouTube(YT.into()));
    assert!(!visual.options.audio);
}

#[test]
fn resolve_you_tube_only_is_case4_skipping_intro_on_both_tracks() {
    let plan = plan(SongMedia { youtube_id: Some(YT.into()), video_gap_sec: 5.0, end_sec: Some(100.0), ..Default::default() });

    assert_eq!(plan.case, 4);
    assert_eq!(plan.visual, None);
    assert!(plan.audio_role_has_video());
    assert_eq!(plan.gap_mode, VideoGapMode::SkipIntro);
    assert_eq!(plan.audio.options.start_sec, 5.0);
    assert_eq!(plan.audio.options.end_sec, Some(105.0));
    assert_eq!(plan.audio_origin_sec(), 5.0);
}

#[test]
fn resolve_mp3_and_cover_only_is_case5() {
    let plan = plan(SongMedia { audio_path: Some(MP3.into()), cover_path: Some("/co.jpg".into()), ..Default::default() });

    assert_eq!(plan.case, 5);
    assert_eq!(plan.background, StaticBackground::Cover);
}

#[test]
fn resolve_local_video_only_is_case6() {
    let plan = plan(SongMedia { video_path: Some(MP4.into()), video_gap_sec: 2.0, ..Default::default() });

    assert_eq!(plan.case, 6);
    assert!(plan.audio_role_has_video());
    assert_eq!(plan.gap_mode, VideoGapMode::SkipIntro);
    assert_eq!(plan.audio_origin_sec(), 2.0);
}

#[test]
fn resolve_mp3_takes_priority_over_video_audio() {
    let plan = plan(SongMedia {
        audio_path: Some(MP3.into()),
        video_path: Some(MP4.into()),
        youtube_id: Some(YT.into()),
        ..Default::default()
    });

    // #MP3 is always the audio; a local video beats YouTube as the picture.
    assert_eq!(plan.case, 2);
}

#[test]
fn resolve_no_media_throws() {
    assert!(resolve(&SongMedia::default(), 720).is_err());
}

#[test]
fn resolve_negative_video_gap_is_clamped_to_zero() {
    let plan = plan(SongMedia { video_path: Some(MP4.into()), video_gap_sec: -3.0, ..Default::default() });
    assert_eq!(plan.video_gap_sec, 0.0);
}

/// Without a cover there is nothing to show (DJ's plan says "cover" even then).
#[test]
fn mp3_alone_has_no_background() {
    let plan = plan(SongMedia { audio_path: Some(MP3.into()), ..Default::default() });
    assert_eq!((plan.case, plan.background), (5, StaticBackground::None));
}

#[test]
fn a_songs_media_and_times() {
    let song = Song {
        audio_path: Some(MP3.into()),
        youtube_id: Some(YT.into()),
        video_gap_sec: Some(1.5),
        start_sec: Some(10.0),
        end_ms: Some(90_000.0),
        ..Default::default()
    };
    let plan = plan(SongMedia::of(&song));

    assert_eq!(plan.case, 3);
    assert_eq!((plan.audio.options.start_sec, plan.audio.options.end_sec), (10.0, Some(90.0)));
    assert_eq!(plan.visual.unwrap().options.start_sec, 11.5);
}

#[test]
fn an_instrumental_is_mixed_with_the_vocals() {
    let plan = plan(SongMedia {
        audio_path: Some("/songs/a/vocals.ogg".into()),
        instrumental_path: Some("/songs/a/instrumental.ogg".into()),
        vocals_gain: 0.3,
        instrumental_gain: 1.7,
        ..Default::default()
    });

    assert_eq!(plan.audio.source, MediaSource::file("/songs/a/vocals.ogg"));
    assert_eq!(plan.audio.options.second_audio, Some("/songs/a/instrumental.ogg".into()));
    assert_eq!((plan.vocals_gain, plan.instrumental_gain), (0.3, 1.0));
}
