//! What the Audio Input and Audio Output panels show.

use serde::{Deserialize, Serialize};
use uk_audio::mics::offered_inputs;
use uk_audio::monitor::LatencyResult;
use uk_audio::{AudioBackend, InputAccess};
use uk_core::game::Difficulty;
use uk_core::localization::text;
use uk_core::players::{self, MicBinding, MicChannelSide, PlayerConfig, input_gain_scale};

use super::{GATE_DB, State};
use crate::outputs::OutputOption;
use crate::ports::Channel;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AudioView {
    /// Higher is newer: answers can overtake each other.
    pub revision: u32,
    pub input: AudioInputView,
    pub output: AudioOutputView,
    pub dj_mic: DjMicView,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AudioInputView {
    pub players: Vec<PlayerView>,
    /// What is wrong with the test; usually empty.
    pub status: String,
    pub calibration: Option<CalibrationView>,
    /// The microphones are a song's: no test and no calibration now.
    pub in_song: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PlayerView {
    pub id: i32,
    pub name: String,
    /// Colour key: blue, red, green, yellow.
    pub color: String,
    pub active: bool,
    /// Their own, or that of all while they have none. Not to be changed while a song runs.
    #[cfg_attr(feature = "specta", specta(type = PlayerDifficulty))]
    pub difficulty: Difficulty,
    pub mic: Option<Mic>,
    /// Why their microphone is not simply there: shared with other programs, or in use by one. `None`: nothing to say.
    pub mic_note: Option<String>,
    /// `mic_note` says that nothing is heard from it, not only that it is shared.
    pub mic_blocked: bool,
    /// This player's list: what others use says by whom. A chosen one that is unplugged is in it. "No microphone" is not.
    pub mic_options: Vec<MicOption>,
    pub input_gain_db: f64,
    pub gate_db: f64,
    /// MIX as a factor: 1 is 100 %, up to about 31.6 (`uk_core::players::mix_scale`).
    pub mix_gain: f64,
    pub mix_muted: bool,
    /// On the game's output.
    pub mic_delay_ms: f64,
    /// Measured on this output, not estimated.
    pub calibrated: bool,
    /// Their microphone is open.
    pub open: bool,
}

/// `uk-core`'s [`Difficulty`] for the page. Its own name, because the app has a `Difficulty` for its commands.
#[cfg(feature = "specta")]
#[derive(specta::Type)]
#[allow(dead_code)]
enum PlayerDifficulty {
    Easy,
    Medium,
    Hard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum Side {
    Left,
    Right,
    Mono,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Mic {
    pub device_id: String,
    pub side: Side,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct MicOption {
    pub mic: Mic,
    pub label: String,
    /// The player who has it: it cannot be chosen.
    pub used_by: Option<String>,
    /// As the player's `mic_note`.
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CalibrationView {
    pub player_id: i32,
    pub running: bool,
    /// How it goes, how it ended, or why it failed.
    pub text: String,
    /// What was measured so far, one per tone that was heard.
    pub trials_ms: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AudioOutputView {
    pub options: Vec<OutputOption>,
    pub game: ChosenOutput,
    pub preview: ChosenOutput,
    /// "JBL Charge 5", or "System default · Speakers".
    pub game_name: String,
    pub latency_ms: f64,
    pub sync_test_runs: bool,
    /// Why the test cannot run now.
    pub sync_test_blocked: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ChosenOutput {
    /// Of one of the options, unless it is not there to choose now.
    pub key: String,
    pub name: String,
    pub gain: f64,
    /// What plays: this key, the key of the output that stands in for it, or empty while nothing can be heard.
    pub playing_key: String,
    /// While another output stands in for the chosen one, or none does: why, for as long as it lasts.
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct DjMicView {
    pub mic: Option<Mic>,
    pub mic_options: Vec<MicOption>,
    pub input_gain_db: f64,
    pub gate_db: f64,
    /// As a player's `mix_gain`.
    pub volume: f64,
    pub on: bool,
    /// Opening it, which can take seconds.
    pub connecting: bool,
    /// A microphone is chosen and no song runs.
    pub can_turn_on: bool,
}

/// An open microphone now.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Meter {
    /// 0: the DJ's.
    pub player_id: i32,
    /// After the gain, before the gate: 0–1 (RMS).
    pub level: f64,
    /// Below the gate: silence for the score and the speakers.
    pub gated: bool,
    /// `None`: no note.
    pub midi_note: Option<f64>,
    pub frequency_hz: Option<f64>,
    /// Scored, but almost silent in the room: which knob helps. Never for the DJ's.
    pub quiet: QuietMicHint,
}

/// `uk-core`'s for the page.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum QuietMicHint {
    #[default]
    None,
    RaiseMix,
    /// MIX alone cannot make up for it.
    RaiseGain,
}

impl From<players::QuietMicHint> for QuietMicHint {
    fn from(hint: players::QuietMicHint) -> Self {
        match hint {
            players::QuietMicHint::None => Self::None,
            players::QuietMicHint::RaiseMix => Self::RaiseMix,
            players::QuietMicHint::RaiseGain => Self::RaiseGain,
        }
    }
}

impl State {
    pub(super) fn view(&self, backend: &dyn AudioBackend) -> AudioView {
        // The backend's list is an old one while a stream is open.
        let mut options = mic_options(backend);
        options.retain(|o| self.present.contains(&o.mic.device_id));
        let chosen = |channel| {
            let output = self.outputs.of(channel);
            let (playing_key, note) = match self.outputs.stand_in_note(channel) {
                Some((key, note)) => (key, Some(note)),
                None => (output.key(), None),
            };
            ChosenOutput { key: output.key(), name: self.outputs.name_of(output), gain: output.gain, playing_key, note }
        };
        AudioView {
            revision: self.revision,
            input: AudioInputView {
                players: self.players.iter().map(|p| self.player_view(p, backend, &options)).collect(),
                status: self.status.clone(),
                calibration: self.calibration.clone(),
                in_song: self.in_song,
            },
            output: AudioOutputView {
                options: self.outputs.options(backend),
                game: chosen(Channel::Game),
                preview: chosen(Channel::Preview),
                game_name: self.outputs.game_name(),
                latency_ms: self.outputs.game_latency_ms(),
                sync_test_runs: self.sync.is_some(),
                sync_test_blocked: self.sync_blocker(),
            },
            dj_mic: self.dj_mic.view(options, !self.song_runs),
        }
    }

    fn player_view(&self, player: &PlayerConfig, backend: &dyn AudioBackend, options: &[MicOption]) -> PlayerView {
        let user_of = |mic: &MicBinding| {
            let uses = |p: &&PlayerConfig| p.id != player.id && p.mic.as_ref().is_some_and(|m| m.conflicts_with(mic));
            self.players.iter().find(uses).map(PlayerConfig::name)
        };
        let own = |o: &MicOption| MicOption { used_by: user_of(&o.mic.clone().into()), ..o.clone() };
        let delay = self.mic_delay(backend, player);
        let access = player.mic.as_ref().map(|mic| backend.input_access(&mic.device_id));
        PlayerView {
            id: player.id,
            name: player.name(),
            color: player.color.clone(),
            active: player.active,
            difficulty: player.difficulty(),
            mic: player.mic.clone().map(Mic::from),
            mic_blocked: access.as_ref().is_some_and(InputAccess::is_blocked),
            mic_note: access.and_then(|a| a.note()),
            mic_options: with_chosen(options.iter().map(own).collect(), player.mic.as_ref()),
            input_gain_db: input_gain_scale::to_db(player.input_gain),
            gate_db: gate_db(player.threshold),
            // Older settings went up to 2.
            mix_gain: player.mix(),
            mix_muted: player.mix_muted,
            mic_delay_ms: delay.ms,
            calibrated: delay.calibrated,
            open: self.mics.as_ref().is_some_and(|mics| mics.input(player.id).is_some()),
        }
    }
}

/// Every microphone, a device with two channels three times.
pub(super) fn mic_options(backend: &dyn AudioBackend) -> Vec<MicOption> {
    let devices = backend.devices();
    let option = |id: &str, side, label| MicOption {
        mic: Mic { device_id: id.to_owned(), side },
        label,
        used_by: None,
        note: backend.input_access(id).note(),
    };
    let of_device = |d: &uk_audio::AudioDevice| {
        let id = d.id.as_str();
        if d.max_input_channels < 2 {
            return vec![option(id, Side::Mono, id.to_owned())];
        }
        vec![
            option(id, Side::Left, text::format("audio_input.left", "{0} — Left", &[id.into()])),
            option(id, Side::Right, text::format("audio_input.right", "{0} — Right", &[id.into()])),
            option(id, Side::Mono, text::format("audio_input.mono", "{0} — Mono (L+R)", &[id.into()])),
        ]
    };
    offered_inputs(&devices).flat_map(of_device).collect()
}

/// The chosen one stays in the list while it is unplugged.
pub(super) fn with_chosen(mut options: Vec<MicOption>, chosen: Option<&MicBinding>) -> Vec<MicOption> {
    let Some(mic) = chosen.cloned().map(Mic::from) else {
        return options;
    };
    if options.iter().all(|o| o.mic != mic) {
        let side = format!("{:?}", mic.side);
        let args = [mic.device_id.as_str().into(), side.into()];
        let label = text::format("audio_input.not_connected", "{0} — {1} (not connected)", &args);
        options.push(MicOption { mic, label, used_by: None, note: None });
    }
    options
}

pub(super) fn gate_db(threshold: f64) -> f64 {
    (20.0 * threshold.max(1e-9).log10()).clamp(*GATE_DB.start(), *GATE_DB.end())
}

impl CalibrationView {
    pub(super) fn started(player: &PlayerConfig) -> Self {
        let text = text::format(
            "audio_input.calibrating",
            "Calibrating {0}: 5 tones on the game speakers — hold the mic in front of them",
            &[player.name().into()],
        );
        Self { player_id: player.id, running: true, text, trials_ms: vec![] }
    }

    pub(super) fn heard(&mut self, player: &PlayerConfig, ms: f64) {
        self.text = text::format("audio_input.calibrating_ms", "Calibrating {0}: {1:F0} ms…", &[player.name().into(), ms.into()]);
        self.trials_ms.push(ms);
    }

    pub(super) fn done(player: &PlayerConfig, result: &LatencyResult, mic_delay_ms: f64) -> Self {
        let trials: Vec<String> = result.trials_ms.iter().map(|ms| format!("{ms:.0}")).collect();
        let text = text::format(
            "audio_input.calibrated",
            "{0}: {1:F0} ms total, mic delay {2} (trials {3})",
            &[player.name().into(), result.median_ms.into(), format!("{mic_delay_ms:.0} ms").into(), trials.join(", ").into()],
        );
        Self { player_id: player.id, running: false, text, trials_ms: result.trials_ms.clone() }
    }

    pub(super) fn failed(player_id: i32, text: String) -> Self {
        Self { player_id, running: false, text, trials_ms: vec![] }
    }
}

impl From<MicBinding> for Mic {
    fn from(mic: MicBinding) -> Self {
        let side = match mic.channel {
            MicChannelSide::Left => Side::Left,
            MicChannelSide::Right => Side::Right,
            MicChannelSide::Mono => Side::Mono,
        };
        Self { device_id: mic.device_id, side }
    }
}

impl From<Mic> for MicBinding {
    fn from(mic: Mic) -> Self {
        let channel = match mic.side {
            Side::Left => MicChannelSide::Left,
            Side::Right => MicChannelSide::Right,
            Side::Mono => MicChannelSide::Mono,
        };
        Self::new(mic.device_id, channel)
    }
}
