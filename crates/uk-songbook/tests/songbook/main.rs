//! The songbook over real HTTP, on a free port of this computer. `fake_app.rs` is the app behind it.

mod fake_app;
// Some of it is for the tests with programs, which are scripts.
#[cfg_attr(not(unix), allow(dead_code))]
mod party;
mod sounds;

mod addresses_tests;
mod audio_endpoint_tests;
mod controls_tests;
mod covers_tests;
mod game_command_tests;
mod mics_tests;
mod people_browser_tests;
mod phone_mic_browser_tests;
mod phone_port_tests;
mod phone_texts_tests;
mod phone_track_tests;
mod preview_clips_tests;
mod preview_endpoint_tests;
mod queue_tests;
mod rating_tests;
mod request_desk_tests;
mod server_tests;
mod singers_tests;
mod sofa_browser_tests;
mod sofa_page_tests;
mod song_facts_tests;
mod songbook_tests;
mod start_tests;
mod tonight_browser_tests;
mod tonight_tests;
