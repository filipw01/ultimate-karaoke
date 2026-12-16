//! How audio latency enters the game. Two measured quantities:
//!
//! - **Output latency** per output device: app plays → audience hears (cable ~15 ms, HDMI/TV 50–150 ms, Bluetooth
//!   150–300 ms). Set with Test sync. The beamer shows the song at [`display_sec`].
//! - **Calibrated total** per player and game output: a tone on the game output → its note recognised by the pitch
//!   analysis (output + air + mic + USB + analysis). The player's mic delay is that minus the output's latency, so
//!   scoring = display − mic delay = clock − total, whether the latency was set or not.

use serde::{Deserialize, Serialize};

/// What kind of speaker an output is — only to estimate its latency while nobody measured it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutputKind {
    /// Built-in speakers, a cable, USB.
    #[default]
    Other,
    Bluetooth,
    /// A TV or monitor over HDMI / DisplayPort.
    Display,
}

/// Uncalibrated players: a typical USB mic plus the pitch analysis (USDX's default MicDelay is 140 ms too).
pub const DEFAULT_INPUT_DELAY_MS: f64 = 140.0;

/// Test sync: a click every this many seconds; the latency range (≤ 800 ms) fits in one period.
pub const SYNC_PERIOD_SEC: f64 = 1.0;

/// Test sync: how long the beamer flash stays on.
pub const SYNC_FLASH_SEC: f64 = 0.1;

/// Game time the audience is hearing now: the clock minus the output latency. The latency is real time; slowed down
/// (`speed` 0.5) it covers only half as much of the song.
pub fn display_sec(clock_sec: f64, output_latency_ms: f64, speed: f64) -> f64 {
    clock_sec - output_latency_ms / 1000.0 * speed
}

/// A speaker nobody measured: what such outputs typically add (Bluetooth 150–300 ms, TV / monitor over HDMI
/// 40–150 ms).
pub fn typical_output_latency_ms(kind: OutputKind) -> f64 {
    match kind {
        OutputKind::Bluetooth => 200.0,
        OutputKind::Display => 80.0,
        OutputKind::Other => 0.0,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MicDelay {
    pub ms: f64,
    /// Measured on this output, not estimated.
    pub calibrated: bool,
}

/// Mic delay of a player on the game output. Calibrated: the total minus the output latency. Not: a typical mic, plus a
/// typical speaker of its kind while the latency is not set either (the display then runs on the clock, so the
/// speaker's delay is still to be bridged).
pub fn mic_delay(calibrated_total_ms: Option<f64>, output_latency_ms: f64, kind: OutputKind) -> MicDelay {
    match calibrated_total_ms {
        Some(total_ms) => MicDelay { ms: (total_ms - output_latency_ms).max(0.0), calibrated: true },
        None => {
            let speaker_ms = if output_latency_ms > 0.0 { 0.0 } else { typical_output_latency_ms(kind) };
            MicDelay { ms: DEFAULT_INPUT_DELAY_MS + speaker_ms, calibrated: false }
        }
    }
}

/// Test sync: whether the beamer flash is on. Clicks leave the app at k · [`SYNC_PERIOD_SEC`] after the first one; the
/// audience hears each one `output_latency_ms` later, so that is when it flashes — the same shift [`display_sec`] gives
/// the lyrics. Flash and click together ⇔ the latency is right.
pub fn sync_flash_on(sec_since_first_click: f64, output_latency_ms: f64) -> bool {
    let heard_sec = sec_since_first_click - output_latency_ms / 1000.0;
    heard_sec >= 0.0 && heard_sec % SYNC_PERIOD_SEC < SYNC_FLASH_SEC
}
