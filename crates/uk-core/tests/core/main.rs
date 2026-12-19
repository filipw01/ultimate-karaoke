//! The tests of `UltrastarDJ.Core.Tests`, one module per C# file and one test per C# test (names in snake case).
//! A C# theory is one test here that goes through its rows.

mod game {
    mod duet_voices_tests;
    mod game_session_tests;
    mod lyrics_mask_tests;
    mod phrase_rating_tests;
    mod player_scorer_tests;
    mod podium_tests;
    mod timing_and_pitch_tests;
}
mod history {
    use chrono::{DateTime, Utc};
    use uk_core::game::Difficulty;
    use uk_core::history::{Performance, SingerResult};

    mod performance_tests;
    mod performance_tracker_tests;
    mod play_counts_tests;
    mod score_lines_tests;
    mod score_trend_tests;
    mod session_summary_tests;
    mod singing_session_tests;

    /// As a version recorded it that did not keep who sang.
    fn singer(player_id: i32, name: Option<&str>, score: i32, possible_score: i32) -> SingerResult {
        SingerResult {
            player_id,
            name: name.map(str::to_owned),
            voice: 0,
            score,
            max_score: 10000,
            possible_score,
            difficulty: None,
            sang: None,
            mic_name: None,
        }
    }

    /// Nobody sang it, and it was stopped.
    fn performance(title: &str, started_at_utc: DateTime<Utc>, sung_sec: f64, length_sec: f64) -> Performance {
        Performance {
            id: 0,
            song_id: format!("s::{title}"),
            artist: "a".into(),
            title: title.into(),
            started_at_utc,
            sung_sec,
            length_sec,
            finished: false,
            difficulty: Some(Difficulty::Easy),
            speed: 1.0,
            session_id: None,
            singers: Vec::new(),
        }
    }
}
mod localization {
    mod text_table_tests;
}
mod playback {
    mod meter_scale_tests;
    mod output_presence_tests;
    mod playback_rules_tests;
    mod stage_view_tests;
}
mod players {
    mod calibration_tests;
    mod input_gain_scale_tests;
    mod mic_activity_tests;
    mod mic_check_tests;
    mod mic_identity_tests;
    mod mic_plan_tests;
    mod mic_presence_tests;
    mod mix_scale_tests;
    mod monitor_mute_tests;
    mod player_difficulty_tests;
    mod quiet_mic_watch_tests;
    mod singers_tests;
}
mod queue {
    mod playlist_tests;
    mod saved_party_tests;
}
/// Not from C#: the app layer's part of the singers' screens.
mod screens {
    mod game_screens_tests;
    mod messages_tests;
    mod qr_code_tests;
}
mod songbook {
    mod guest_requests_tests;
    mod lookup_allowance_tests;
    mod phone_mp3_tests;
    mod preview_clip_cache_tests;
    mod preview_clip_tests;
    mod rating_rounds_tests;
    mod songbook_address_tests;
    mod songbook_catalog_tests;
}
mod songs {
    mod chart_text_tests;
    mod duet_detection_tests;
    mod load_failure_tests;
    mod real_corpus_tests;
    mod song_details_tests;
    mod song_facets_tests;
    mod song_marks_tests;
    mod song_picture_tests;
    mod song_query_tests;
    mod song_ratings_tests;
    mod song_search_tests;
    mod song_validator_tests;
    mod source_availability_tests;
    mod ultra_star_parser_tests;
    mod usdb_text_files_tests;
    mod value_list_tests;
}
mod timing {
    mod latency_model_tests;
    mod song_timeline_tests;
    mod speed_round_tests;
}
mod updates {
    mod release_notes_tests;
}
mod yt_dlp_version_tests;

/// Not from C#: the charts all three parsers of the app are tested with.
mod chart_fixtures_tests;
mod settings_json_tests;
mod window_placement_tests;

/// Equal to `digits` decimals, as xUnit's `Assert.Equal(expected, actual, precision)`.
#[track_caller]
fn assert_close(expected: f64, actual: f64, digits: i32) {
    let scale = 10f64.powi(digits);
    assert!((expected * scale).round() == (actual * scale).round(), "expected {expected}, got {actual} ({digits} decimals)");
}

fn set(values: &[&str]) -> std::collections::HashSet<String> {
    values.iter().map(|v| (*v).to_owned()).collect()
}
