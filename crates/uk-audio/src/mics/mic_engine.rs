use std::sync::{Arc, Weak};

use uk_core::players::MicBinding;

use super::worker::Worker;
use super::{ANALYZE_PERIOD, MicInput, MicPipeline, PitchSample};
use crate::{AudioBackend, AudioError, AudioLine, InputCallback};

/// What to open for one player.
#[derive(Debug, Clone, PartialEq)]
pub struct MicSlot {
    pub player_id: i32,
    pub mic: MicBinding,
    pub input_gain: f64,
    pub threshold: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MicEvent {
    /// Every player's pitch, 30 times a second.
    Analyzed(Vec<PitchSample>),
    /// A device's stream stopped on its own: it was unplugged. Once per device.
    DeviceLost(String),
}

/// The microphones of a song or of the settings page: one stream per device, whose channels go to the players' chains
/// (two players share a SingStar dongle), and a thread that reads the pitch. Dropping it closes everything.
pub struct MicEngine {
    /// Before `lines`: it stops first.
    worker: Option<Worker>,
    lines: Arc<Vec<Line>>,
    inputs: Vec<Arc<MicInput>>,
    not_responding: Vec<i32>,
}

struct Line {
    device_id: String,
    line: Box<dyn AudioLine>,
}

impl MicEngine {
    /// Opens what can be opened; a player whose mic is missing or refuses is left out, and the others play without
    /// them. `on_event` runs on the analysis thread; the engine may be dropped from inside it.
    pub fn start(backend: &dyn AudioBackend, slots: &[MicSlot], mut on_event: impl FnMut(MicEvent) + Send + 'static) -> Self {
        let mut devices: Vec<(String, Vec<MicPipeline>)> = vec![];
        for slot in slots {
            let Some(info) = backend.find(&slot.mic.device_id).filter(|d| d.is_input()) else {
                log::warn!("Mic device missing: {}", slot.mic.device_id);
                continue;
            };
            let pipeline = MicPipeline::new(slot.player_id, slot.mic.channel, info.default_sample_rate_hz);
            pipeline.input().set_input_gain(slot.input_gain);
            pipeline.input().set_threshold(slot.threshold);
            match devices.iter_mut().find(|(id, _)| *id == info.id) {
                Some((_, pipelines)) => pipelines.push(pipeline),
                None => devices.push((info.id, vec![pipeline])),
            }
        }

        let (mut lines, mut running, mut not_responding) = (vec![], vec![], vec![]);
        for (device_id, pipelines) in devices {
            let inputs = pipelines.iter().map(|p| p.input().clone()).collect();
            match backend.open_input(&device_id, 2, input_callback(inputs)) {
                Ok(line) => {
                    lines.push(Line { device_id, line });
                    running.extend(pipelines);
                }
                Err(AudioError::NotResponding(_)) => not_responding.extend(pipelines.iter().map(|p| p.input().player_id())),
                Err(e) => log::error!("Cannot open mic device {device_id}: {e}"),
            }
        }

        let inputs: Vec<_> = running.iter().map(|p| p.input().clone()).collect();
        let lines = Arc::new(lines);
        let worker = (!lines.is_empty()).then(|| {
            log::info!("Mic engine started: {} players on {} devices", inputs.len(), lines.len());
            let lines = Arc::downgrade(&lines);
            let mut reported = vec![];
            Worker::start("mic analysis", ANALYZE_PERIOD, move || {
                let samples = running.iter_mut().map(MicPipeline::analyze).collect();
                for device_id in lost(&lines, &mut reported) {
                    log::warn!("Mic device stopped: {device_id}");
                    on_event(MicEvent::DeviceLost(device_id));
                }
                // Not if an event before this one stopped the engine.
                if lines.strong_count() > 0 {
                    on_event(MicEvent::Analyzed(samples));
                }
            })
        });
        Self { worker, lines, inputs, not_responding }
    }

    /// At least one mic is open.
    pub fn is_running(&self) -> bool {
        self.worker.is_some()
    }

    /// The open mics: for the monitor mix, the meters, and changing gain and gate while they run.
    pub fn inputs(&self) -> &[Arc<MicInput>] {
        &self.inputs
    }

    pub fn input(&self, player_id: i32) -> Option<&Arc<MicInput>> {
        self.inputs.iter().find(|i| i.player_id() == player_id)
    }

    /// Players whose device did not answer. It is there but did not start, so they should keep it.
    pub fn not_responding(&self) -> &[i32] {
        &self.not_responding
    }

    /// The open streams by device.
    pub fn lines(&self) -> impl Iterator<Item = (&str, &dyn AudioLine)> {
        self.lines.iter().map(|l| (l.device_id.as_str(), &*l.line))
    }
}

/// Devices that stopped since the last call. `lines` is held only in here: an engine dropped from an event closes its
/// streams at once.
fn lost(lines: &Weak<Vec<Line>>, reported: &mut Vec<String>) -> Vec<String> {
    let Some(lines) = lines.upgrade() else { return vec![] };
    let new = |l: &&Line| !l.line.is_active() && !reported.contains(&l.device_id);
    let lost: Vec<String> = lines.iter().filter(new).map(|l| l.device_id.clone()).collect();
    reported.extend(lost.iter().cloned());
    lost
}

/// The callback of one device: every player's channel out of the same block.
pub fn input_callback(inputs: Vec<Arc<MicInput>>) -> InputCallback {
    // Far above any driver's default block.
    let mut scratch = vec![0f32; 4096];
    Box::new(move |interleaved, _, channels, _| {
        for block in interleaved.chunks(scratch.len() * channels) {
            for input in &inputs {
                input.process(block, block.len() / channels, channels, &mut scratch);
            }
        }
    })
}
