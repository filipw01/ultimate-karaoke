//! Everything here runs without a device and makes no sound, except `device_tests`, which are ignored unless asked for.

mod capture_cards_tests;
mod device_tests;
mod device_watch_tests;
mod device_watchdog_tests;
mod dsp_tests;
mod editor;
mod latency_test_tests;
mod mic_engine_tests;
mod mic_gate_tests;
mod mic_pace_tests;
mod phone_tests;
mod microphone_in_use_tests;
mod monitor_mixer_tests;
mod realtime_tests;
mod recorder_tests;
mod score_determinism_tests;
mod soft_limiter_tests;
mod sound_server_sink_tests;
mod support;
mod sync_clicks_tests;
mod voice_tests;

/// Counts what is allocated inside an audio callback, in every test of this binary.
#[global_allocator]
static ALLOCATOR: uk_audio::realtime::CountingAllocator = uk_audio::realtime::CountingAllocator;
