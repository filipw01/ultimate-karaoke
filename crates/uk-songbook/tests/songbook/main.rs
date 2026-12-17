//! The songbook over real HTTP, on a free port of this computer. `fake_app.rs` is the app behind it.

mod fake_app;
// Some of it is for the tests with programs, which are scripts.
#[cfg_attr(not(unix), allow(dead_code))]
mod party;

mod addresses_tests;
mod cloudflare_tunnel_tests;
mod dj_command_tests;
mod pages_tests;
mod phone_audio_source_tests;
mod phone_texts_tests;
mod request_desk_tests;
mod server_tests;
mod songbook_tests;
