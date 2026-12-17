//! Singing along: the level, and the pitch beside what the singer heard when they sang it.

use std::sync::{Arc, OnceLock};

use uk_audio::clock;
use uk_audio::mics::{ANALYSIS_WINDOW, MicEngine, MicEvent, MicInput, MicSlot};
use uk_core::localization::text;
use uk_core::players::MicBinding;

use super::{EditorAudio, EditorMessage, Inner, Microphone, MicrophoneMessage};
use crate::desk::{Mic, Side, not_responding_detail};
use crate::{Answer, RECOGNITION_MS, lock};

/// As the Creator Tool's meter: speech close to the microphone fills about half of it.
const METER_GAIN: f64 = 3.0;
const OVERLOADED: f64 = 0.98;
/// What calibrating adds that the mixer's times already have: the tone waits in the output's buffer.
const BUFFERED_MS: f64 = 2.0 * 512.0 / 48.0;

/// The pitch is that of the middle of the window it is read from.
const READ_FROM_MS: f64 = ANALYSIS_WINDOW as f64 / 2.0 / 48.0;

pub struct EditorMic {
    pub binding: MicBinding,
    pub gain: f64,
    /// `None` while a passage is recorded with it.
    pub engine: Option<MicEngine>,
}

impl EditorAudio {
    /// Each side of a two-channel dongle by itself, and both together.
    pub fn microphones(&self) -> Vec<Microphone> {
        let default = self.inner.devices.default_microphone();
        let mut default_is_told = false;
        let options = self.inner.devices.microphones().into_iter().map(|option| {
            let is_default = !default_is_told && default.as_ref() == Some(&option.mic.device_id);
            default_is_told |= is_default;
            Microphone { id: id_of(&option.mic), name: option.label, is_default }
        });
        options.collect()
    }

    /// In place of the one before. Takes seconds when it does not answer.
    pub fn open_microphone(&self, id: &str, gain: f64) -> Answer<()> {
        let mic = mic_of(id).ok_or_else(|| format!("{id}: no microphone"))?;
        let mut state = lock(&self.inner.state);
        if state.recording.is_some() {
            return Err(text::get("recorder.busy", "Not while a passage is being recorded"));
        }
        state.mic = None;
        let mut mic = EditorMic { binding: mic.into(), gain, engine: None };
        self.inner.start_microphone(&mut mic)?;
        state.mic = Some(mic);
        Ok(())
    }

    pub fn set_gain(&self, gain: f64) {
        if let Some(mic) = &mut lock(&self.inner.state).mic {
            mic.gain = gain;
            mic.engine.iter().flat_map(MicEngine::inputs).for_each(|input| input.set_input_gain(gain));
        }
    }

    pub fn close_microphone(&self) {
        let mic = lock(&self.inner.state).mic.take();
        drop(mic);
    }
}

impl Inner {
    /// From the moment the mixer says the song is heard to the moment a note sung with it comes from the driver.
    pub(super) fn sung_after_ms(&self, mic: &MicBinding) -> f64 {
        (self.devices.round_trip_ms(mic) - BUFFERED_MS - RECOGNITION_MS).max(0.0)
    }

    pub(super) fn start_microphone(self: &Arc<Self>, mic: &mut EditorMic) -> Answer<()> {
        // No gate: the page draws what there is.
        let slot = MicSlot { player_id: 0, mic: mic.binding.clone(), input_gain: mic.gain, threshold: 0.0 };
        let delay_us = (self.sung_after_ms(&mic.binding) + READ_FROM_MS) * 1e3;
        let input: Arc<OnceLock<Arc<MicInput>>> = Arc::default();
        let (inner, its_input) = (Arc::downgrade(self), input.clone());
        let mut is_lost = false;
        let engine = MicEngine::start(self.backend.clone(), &[slot], move |event| {
            // Not the state's lock: who holds it may be waiting for this thread to end.
            let Some(inner) = inner.upgrade() else { return };
            let message = match event {
                MicEvent::DeviceLost(_) => {
                    is_lost = true;
                    MicrophoneMessage { lost: true, ..Default::default() }
                }
                MicEvent::DeviceBack(_) => {
                    is_lost = false;
                    return;
                }
                MicEvent::Analyzed(_) if is_lost => return,
                MicEvent::Analyzed(samples) => {
                    let (Some(sample), Some(input)) = (samples.first(), its_input.get()) else {
                        return;
                    };
                    let peak = input.take_peak();
                    let is_sung = sample.midi_note >= 0.0 && sample.frequency_hz > 0.0;
                    let heard_sec = lock(&inner.heard).at_us(clock::now_us() - delay_us);
                    MicrophoneMessage {
                        note: (sample.midi_note >= 0.0).then_some(sample.midi_note),
                        pitch: is_sung.then(|| 69.0 + 12.0 * (sample.frequency_hz / 440.0).log2()),
                        song_ms: heard_sec.map(|sec| sec * 1e3),
                        ..MicrophoneMessage::of_peak(peak)
                    }
                }
            };
            inner.tell(EditorMessage::Microphone(message));
        });
        if !engine.is_running() || !engine.waiting().is_empty() {
            let why = if engine.not_responding().is_empty() {
                text::get("audio_input.cannot_open_mic", "Could not open the microphone (see log)")
            } else {
                not_responding_detail(&mic.binding.device_id)
            };
            return Err(why);
        }
        if let Some(first) = engine.inputs().first() {
            let _ = input.set(first.clone());
        }
        mic.engine = Some(engine);
        Ok(())
    }
}

impl MicrophoneMessage {
    pub(super) fn of_peak(peak: f64) -> Self {
        Self { level: (peak * METER_GAIN).min(1.0), overloaded: peak >= OVERLOADED, ..Self::default() }
    }
}

/// `right|USB mic`: the side first, because a name can have anything in it.
fn id_of(mic: &Mic) -> String {
    let side = match mic.side {
        Side::Left => "left",
        Side::Right => "right",
        Side::Mono => "mono",
    };
    format!("{side}|{}", mic.device_id)
}

fn mic_of(id: &str) -> Option<Mic> {
    let (side, device_id) = id.split_once('|')?;
    let side = match side {
        "left" => Side::Left,
        "right" => Side::Right,
        "mono" => Side::Mono,
        _ => return None,
    };
    Some(Mic { device_id: device_id.into(), side })
}
