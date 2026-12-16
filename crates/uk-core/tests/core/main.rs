//! The tests of `UltrastarDJ.Core.Tests`, one module per C# file and one test per C# test (names in snake case).
//! A C# theory is one test here that goes through its rows.

mod displays {
    mod display_config_tests;
    mod single_screen_tests;
    mod window_placement_tests;
}
mod game {
    mod duet_voices_tests;
    mod game_session_tests;
    mod phrase_rating_tests;
    mod player_scorer_tests;
    mod podium_tests;
    mod timing_and_pitch_tests;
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
    mod mic_presence_tests;
    mod monitor_mute_tests;
}
mod queue {
    mod playlist_tests;
    mod saved_party_tests;
}
mod songbook {
    mod guest_requests_tests;
    mod songbook_address_tests;
    mod songbook_catalog_tests;
}
mod songs {
    mod duet_detection_tests;
    mod load_failure_tests;
    mod real_corpus_tests;
    mod song_details_tests;
    mod song_facets_tests;
    mod song_marks_tests;
    mod song_picture_tests;
    mod song_query_tests;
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
}
mod updates {
    mod release_notes_tests;
}
mod yt_dlp_version_tests;

/// Not from C#: the charts all three parsers of the app are tested with.
mod chart_fixtures_tests;
mod settings_json_tests;

/// Equal to `digits` decimals, as xUnit's `Assert.Equal(expected, actual, precision)`.
#[track_caller]
fn assert_close(expected: f64, actual: f64, digits: i32) {
    let scale = 10f64.powi(digits);
    assert!((expected * scale).round() == (actual * scale).round(), "expected {expected}, got {actual} ({digits} decimals)");
}

fn set(values: &[&str]) -> std::collections::HashSet<String> {
    values.iter().map(|v| (*v).to_owned()).collect()
}

/// A file's text as C#'s `File.ReadAllText` gives it: UTF-8 unless a byte order mark says otherwise, the mark removed,
/// bytes that are not valid replaced.
fn read_all_text(path: &std::path::Path) -> String {
    let bytes = std::fs::read(path).unwrap();
    let utf_16 = |bytes: &[u8], unit: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = bytes.as_chunks().0.iter().copied().map(unit).collect();
        String::from_utf16_lossy(&units)
    };
    match &bytes[..] {
        [0xff, 0xfe, text @ ..] => utf_16(text, u16::from_le_bytes),
        [0xfe, 0xff, text @ ..] => utf_16(text, u16::from_be_bytes),
        [0xef, 0xbb, 0xbf, text @ ..] | text => String::from_utf8_lossy(text).into_owned(),
    }
}
