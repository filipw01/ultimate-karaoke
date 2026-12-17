use super::mix_scale;

/// The knob that makes a mic audible on the speaker.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum QuietMicHint {
    #[default]
    None,
    RaiseMix,
    /// MIX alone cannot make up for it.
    RaiseGain,
}

/// Notices a mic the game hears (above the gate) but nobody hears on the speaker: scored, yet almost silent in the room.
/// Judged by the loudest of the last words, so pauses between words change nothing; gone as soon as a knob is raised, the
/// mic is muted or its MIX is 0 — then it is meant to be silent.
#[derive(Debug, Clone, Default)]
pub struct QuietMicWatch {
    voice: f64,
    voice_sec: f64,
    last_voice_sec: f64,
    last_sec: Option<f64>,
    quiet: bool,
}

impl QuietMicWatch {
    /// RMS on the speaker below which a voice drowns beside a song (a normal one is at about −20 dBFS).
    pub const QUIET_DB: f64 = -34.0;
    /// Loud enough again: a little above, so it does not come and go around the limit.
    pub const ENOUGH_DB: f64 = -31.0;
    /// This much singing before it says anything — not for a cough.
    pub const NEEDED_VOICE_SEC: f64 = 1.0;
    /// Silence after which the next singer is judged afresh.
    pub const FORGET_SEC: f64 = 10.0;

    const FALL_DB_PER_SEC: f64 = 3.0;

    /// Called at meter rate.
    ///
    /// - `now_sec`: a steady clock.
    /// - `level`: RMS after the input gain.
    /// - `gated`: below the gate: the game hears nothing.
    /// - `mix`: the MIX factor ([`mix_scale`]).
    /// - `muted`: muted on the speaker.
    pub fn update(&mut self, now_sec: f64, level: f64, gated: bool, mix: f64, muted: bool) -> QuietMicHint {
        let passed_sec = self.last_sec.map_or(0.0, |last_sec| (now_sec - last_sec).clamp(0.0, 0.5));
        self.last_sec = Some(now_sec);
        if !gated && level > 0.0 {
            self.voice_sec += passed_sec;
            self.voice = level.max(self.voice * 10f64.powf(-Self::FALL_DB_PER_SEC * passed_sec / 20.0));
            self.last_voice_sec = now_sec;
        } else if now_sec - self.last_voice_sec > Self::FORGET_SEC {
            (self.voice, self.voice_sec, self.quiet) = (0.0, 0.0, false);
        }

        if muted || mix <= 0.0 || self.voice_sec < Self::NEEDED_VOICE_SEC {
            self.quiet = false;
            return QuietMicHint::None;
        }

        let limit_db = if self.quiet { Self::ENOUGH_DB } else { Self::QUIET_DB };
        self.quiet = 20.0 * (self.voice * mix).log10() < limit_db;
        if !self.quiet {
            QuietMicHint::None
        } else if 10f64.powf(Self::ENOUGH_DB / 20.0) / self.voice <= mix_scale::max_gain() {
            QuietMicHint::RaiseMix
        } else {
            QuietMicHint::RaiseGain
        }
    }
}
