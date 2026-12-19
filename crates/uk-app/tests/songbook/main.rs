//! The songbook service over the real library and the real server; phones ask over HTTP. Not from C#: `SongbookService`
//! has no tests there.

// Some of it is for the tests with programs, which are scripts.
#[cfg_attr(not(unix), allow(dead_code))]
mod app;
mod control_tests;
mod guest_tests;
#[cfg(unix)]
mod phone_sounds_tests;
mod service_tests;
