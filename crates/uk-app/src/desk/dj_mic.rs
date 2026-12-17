//! The DJ's microphone, for announcements: heard on the game's output while no song runs. It has streams of its own, so it
//! never touches the singers'. It is off when the app starts and after every song.

use std::sync::Arc;

use uk_audio::clock::now_us;
use uk_audio::mics::{MicEngine, MicEvent, MicInput, MicSlot, PitchSample};
use uk_audio::monitor::MonitorMixer;
use uk_audio::{AudioBackend, AudioDevice};
use uk_core::localization::text;
use uk_core::players::{DjMicConfig, input_gain_scale};
use uk_core::settings::SettingsStore;
use uk_store::JsonSettingsStore;

use super::view::{MicOption, gate_db, with_chosen};
use super::{
    AudioDesk, DeskEvent, DjMicView, Inbox, Inner, Meter, Mic, State, adopt_id, disconnected, gain_of, mix_of,
    not_responding_detail, output_missing, threshold_of,
};
use crate::ports::Channel;
use crate::{Answer, Notice};

const SETTINGS: &str = "dj-mic";
/// The players are 1 to 4.
const SLOT: i32 = 0;

pub(super) struct DjMic {
    config: DjMicConfig,
    streams: Option<Streams>,
    /// Which attempt to turn it on; another one, or turning it off, makes the one under way worthless.
    attempt: u64,
    connecting: bool,
    /// Switched on in the settings panel: closing the panel switches it off.
    by_test: bool,
}

struct Streams {
    mixer: MonitorMixer,
    mics: MicEngine,
}

enum Failed {
    Mic,
    NotResponding,
    Output,
}

impl AudioDesk {
    pub fn set_dj_mic(&self, mic: Option<Mic>) -> Answer<()> {
        self.update_dj_mic(|config| config.mic = mic.map(Into::into))
    }

    pub fn set_dj_mic_gain_db(&self, db: f64) -> Answer<()> {
        self.update_dj_mic(|config| config.input_gain = gain_of(db))
    }

    pub fn set_dj_mic_gate_db(&self, db: f64) -> Answer<()> {
        self.update_dj_mic(|config| config.threshold = threshold_of(db))
    }

    pub fn set_dj_mic_volume(&self, volume: f64) -> Answer<()> {
        self.update_dj_mic(|config| *config = config.clone().with_mix(mix_of(volume)))
    }

    fn update_dj_mic(&self, change: impl FnOnce(&mut DjMicConfig)) -> Answer<()> {
        self.inner.change(|state| {
            let mut config = state.dj_mic.config.clone();
            change(&mut config);
            self.inner.store.save(SETTINGS, &config).map_err(|e| e.to_string())?;
            let another = config.mic != state.dj_mic.config.mic;
            state.dj_mic.config = config;
            if another {
                state.dj_mic.turn_off();
            }
            state.dj_mic.apply();
            state.say(DeskEvent::Changed);
            Ok(())
        })
    }

    /// On if it is off, and the other way round. `by_test`: the settings panel asks, so [`stop_tests`](Self::stop_tests)
    /// switches it off again. Opening a microphone that does not answer takes seconds; what goes wrong is a notice.
    pub fn toggle_dj_mic(&self, by_test: bool) {
        let inner = &self.inner;
        let Some((attempt, slot, output)) = inner.change(|state| state.begin_dj_mic(inner, by_test)) else {
            return;
        };

        // Not under the lock: the stage must not wait for a device that does not answer.
        let sender = inner.inbox.clone();
        let opened = Streams::open(&inner.backend, slot, &output, move |device_id| {
            let _ = sender.send(Inbox::DjMicLost { engine: attempt, device_id });
        });
        inner.change(|state| {
            if state.dj_mic.attempt != attempt {
                return;
            }
            state.dj_mic.connecting = false;
            match opened {
                Ok(streams) => {
                    log::info!("DJ mic on");
                    state.dj_mic.streams = Some(streams);
                    state.dj_mic.apply();
                    let _ = inner.inbox.send(Inbox::Wake);
                }
                Err(failed) => state.tell(state.dj_mic.notice_of(failed)),
            }
            state.say(DeskEvent::Changed);
        });
    }

    /// The panel was closed: no microphone stays open in the background.
    pub fn stop_tests(&self) {
        self.test_mics(&[]);
        self.inner.change(|state| {
            if state.dj_mic.by_test {
                state.dj_mic.turn_off();
                state.say(DeskEvent::Changed);
            }
        });
    }
}

impl State {
    fn begin_dj_mic(&mut self, inner: &Inner, by_test: bool) -> Option<(u64, MicSlot, (String, usize))> {
        self.say(DeskEvent::Changed);
        if self.dj_mic.is_on() || self.dj_mic.connecting {
            self.dj_mic.turn_off();
            return None;
        }
        let calibrating = self.calibration.as_ref().is_some_and(|c| c.running);
        let config = self.dj_mic.config.clone();
        let mic = config.mic.filter(|_| !self.song_runs && !self.in_song && !calibrating)?;
        let Some(output) = self.outputs.game_device(&*inner.backend) else {
            self.tell(Notice::warning(title(), output_missing()));
            return None;
        };
        self.dj_mic.attempt += 1;
        self.dj_mic.connecting = true;
        self.dj_mic.by_test = by_test;
        let offset = self.outputs.routed(Channel::Game).channel_offset.max(0) as usize;
        let slot = MicSlot { player_id: SLOT, mic, input_gain: config.input_gain, threshold: config.threshold };
        Some((self.dj_mic.attempt, slot, (output, offset)))
    }

    pub(super) fn dj_mic_lost(&mut self, attempt: u64, device_id: &str) {
        if self.dj_mic.attempt != attempt {
            return;
        }
        self.present.remove(device_id);
        if let Some(watch) = &self.watch {
            watch.lost(device_id);
        }
        self.dj_mic.turn_off();
        self.tell(Notice::warning(disconnected(), format!("{} ({device_id})", title())));
        self.say(DeskEvent::Changed);
    }

    /// The open microphones, the DJ's included.
    pub(super) fn meters(&mut self, heard: &[PitchSample]) -> Vec<Meter> {
        let now_sec = now_us() / 1e6;
        let (players, quiet, in_song) = (&self.players, &mut self.quiet, self.in_song);
        let mut quiet_of = |input: &MicInput| {
            let player = players.iter().find(|p| p.id == input.player_id())?;
            let watch = quiet.entry(player.id).or_default();
            let muted = player.muted_in_monitor(in_song);
            Some(watch.update(now_sec, input.level_rms(), input.is_gated(), player.mix(), muted))
        };
        let singers = self.mics.iter().flat_map(|mics| mics.inputs());
        let meters = singers.chain(self.dj_mic.streams.iter().flat_map(|s| s.mics.inputs())).map(|input| {
            let note = heard.iter().find(|s| s.player_id == input.player_id() && s.midi_note >= 0.0);
            Meter {
                player_id: input.player_id(),
                level: input.level_rms(),
                gated: input.is_gated(),
                midi_note: note.map(|s| s.midi_note),
                frequency_hz: note.map(|s| s.frequency_hz),
                quiet: quiet_of(input).unwrap_or_default().into(),
            }
        });
        meters.collect()
    }
}

impl DjMic {
    pub fn load(store: &JsonSettingsStore, backend: &dyn AudioBackend) -> Self {
        let mut config: DjMicConfig = store.load(SETTINGS, DjMicConfig::default());
        if config.mic.as_mut().is_some_and(|mic| adopt_id(mic, backend))
            && let Err(e) = store.save(SETTINGS, &config)
        {
            log::warn!("The DJ's microphone could not be saved: {e}");
        }
        Self { config, streams: None, attempt: 0, connecting: false, by_test: false }
    }

    pub fn is_on(&self) -> bool {
        self.streams.is_some()
    }

    pub fn turn_off(&mut self) {
        self.attempt += 1;
        self.connecting = false;
        self.by_test = false;
        if self.streams.take().is_some() {
            log::info!("DJ mic off");
        }
    }

    fn apply(&mut self) {
        let Some(streams) = &mut self.streams else {
            return;
        };
        for input in streams.mics.inputs() {
            input.set_input_gain(self.config.input_gain);
            input.set_threshold(self.config.threshold);
        }
        streams.mixer.set_gain(SLOT, self.config.mix());
        streams.mixer.open_if_audible();
    }

    fn notice_of(&self, failed: Failed) -> Notice {
        let device = self.config.mic.as_ref().map(|m| m.device_id.as_str()).unwrap_or_default();
        match failed {
            Failed::NotResponding => {
                let who = format!("{} ({device})", title());
                Notice::warning(text::get("mic.not_responding", "Mic doesn't answer"), not_responding_detail(&who))
            }
            Failed::Mic => {
                Notice::warning(title(), text::get("audio_input.cannot_open_mic", "Could not open the microphone (see log)"))
            }
            Failed::Output => Notice::warning(
                title(),
                text::get("audio_input.cannot_open_monitor", "Could not open the monitor output (see log)"),
            ),
        }
    }

    pub fn view(&self, options: Vec<MicOption>, allowed: bool) -> DjMicView {
        DjMicView {
            mic: self.config.mic.clone().map(Mic::from),
            mic_options: with_chosen(options, self.config.mic.as_ref()),
            input_gain_db: input_gain_scale::to_db(self.config.input_gain),
            gate_db: gate_db(self.config.threshold),
            volume: self.config.mix(),
            on: self.is_on(),
            connecting: self.connecting,
            can_turn_on: allowed && self.config.mic.is_some(),
        }
    }
}

impl Streams {
    fn open(
        backend: &Arc<dyn AudioBackend>,
        slot: MicSlot,
        (output, offset): &(String, usize),
        on_lost: impl Fn(String) + Send + 'static,
    ) -> Result<Self, Failed> {
        let mics = MicEngine::start(backend.clone(), &[slot], move |event| {
            if let MicEvent::DeviceLost(device_id) = event {
                on_lost(device_id);
            }
        });
        // It is switched on by hand, so one that is not there is not waited for.
        if !mics.waiting().is_empty() {
            return Err(Failed::Mic);
        }
        if !mics.is_running() {
            return Err(if mics.not_responding().is_empty() { Failed::Mic } else { Failed::NotResponding });
        }
        let mut mixer = MonitorMixer::new(backend.clone());
        if backend.find(output).is_some_and(|d: AudioDevice| d.is_output()) {
            mixer.start(output, *offset, mics.inputs());
            mixer.open_if_audible();
        }
        if mixer.is_running() { Ok(Self { mixer, mics }) } else { Err(Failed::Output) }
    }
}

fn title() -> String {
    text::get("dj_mic.title", "DJ mic")
}
