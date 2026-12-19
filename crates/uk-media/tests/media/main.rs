//! The C# tests of `UltrastarDJ.Media.Tests`, one module per file, and the tests of what is new here. `mpv_player_tests`
//! uses the system's libmpv (and ffmpeg, to make a video); without them it says so and passes.

mod audio_device_list_tests;
mod follow_rule_tests;
mod frame_bus_tests;
mod media_channel_tests;
mod media_game_clock_tests;
mod media_source_resolver_tests;
mod mpv_player_tests;
mod output_kinds_tests;
mod playback_error_tests;
mod song_start_tests;
mod sound_position_tests;
mod two_tracks_tests;
mod youtube_streams_tests;

use std::time::{Duration, Instant};

/// Waits until `done`, or fails after some seconds.
fn wait_until(what: &str, done: impl Fn() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(10), "never happened: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}
