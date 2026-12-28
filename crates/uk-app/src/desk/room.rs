//! Shared, validated microphone edits from the TV and Room.
use super::*;
use uk_core::players::{MicColor, MicMark};
use uk_songbook::room::{self, Page, Section, Value};

impl AudioDesk {
    /// Linux hides virtual devices from the picker. A configured virtual input is still usable.
    pub fn connected_input(&self, id: &str) -> bool {
        self.inner.backend.find(id).is_some_and(|d| d.is_input())
    }

    pub fn heard_id(&self) -> Option<i32> {
        self.inner.state().heard_id
    }

    pub fn set_heard(&self, id: Option<i32>) -> Answer<()> {
        self.inner.change(|s| {
            if s.in_song || !s.audition || id.is_some_and(|id| !s.tested.contains(&id)) {
                return Err(disconnected().into());
            }
            s.heard_id = id;
            s.apply_mix(&self.inner);
            s.say(DeskEvent::Changed);
            Ok(())
        })
    }

    pub fn voices_gain(&self, gain: f64) {
        self.inner.change(|s| {
            s.voices_gain = gain.clamp(0., 1.);
            s.apply_mix(&self.inner);
        });
    }

    pub fn microphone_settings(&self, difficulty: Difficulty) -> Section {
        let options = self.mic_options();
        let devices: Vec<_> = options.into_iter().map(|o| o.mic.device_id).collect();
        let s = self.inner.state();
        let mut rows = vec![room::default_difficulty(difficulty)];
        for player in &s.players {
            let delay = s.mic_delay(&*self.inner.backend, player).ms.round() as usize;
            let mut of_player = room::microphone(player, delay, &devices, s.off_tonight.contains(&player.id), s.in_song);
            // A phone has no device to choose, and it is never played over the speakers
            if s.seats.is_phone(player.id) {
                let of_a_device = ["room_mics_device", "room_mics_side", "room_mix"];
                of_player.retain(|row| !of_a_device.iter().any(|id| row.id.ends_with(id)));
            }
            rows.extend(of_player);
        }
        Section { page: Page::Microphones, rows }
    }

    pub fn copy_loudness(&self, id: i32) -> Answer<()> {
        self.inner.change(|s| {
            let source = s.player(id)?.clone();
            for target in s.players.iter().map(|player| player.id).collect::<Vec<_>>() {
                s.update(&self.inner, target, |p| {
                    p.input_gain = source.input_gain;
                    p.threshold = source.threshold;
                })?;
            }
            Ok(())
        })
    }

    pub fn change_mic_setting(&self, key: &str, value: Value) -> Answer<()> {
        let (id, setting) = key.split_once('.').ok_or_else(disconnected)?;
        let id = id.parse::<i32>().map_err(|_| disconnected())?;
        let edit = |change: fn(&mut PlayerConfig, String), v| self.inner.change(|s| s.update(&self.inner, id, |p| change(p, v)));
        match (setting, value) {
            ("room_mic_name", Value::Text(v)) => edit(|p, v| p.mic_name = PlayerConfig::clean_name(&v), v),
            ("room_color", Value::Text(v)) if MicColor::from_key(&v).is_some() => edit(|p, v| p.color = v, v),
            ("room_mark", Value::Text(v)) => {
                let mark =
                    MicMark::ALL.into_iter().find(|m| format!("{m:?}").eq_ignore_ascii_case(&v)).ok_or_else(disconnected)?;
                self.inner.change(|s| s.update(&self.inner, id, |p| p.mark = mark))
            }
            ("room_mics_device", Value::Text(device)) if device.is_empty() => self.set_mic(id, None),
            ("room_mics_device" | "room_mics_side", Value::Text(v)) => {
                let old = self.inner.state().player(id)?.mic.clone().map(Mic::from);
                let options = self.mic_options();
                let mic = options
                    .into_iter()
                    .map(|o| o.mic)
                    .find(|m| {
                        if setting == "room_mics_side" {
                            old.as_ref().is_some_and(|o| o.device_id == m.device_id)
                                && format!("{:?}", m.side).eq_ignore_ascii_case(&v)
                        } else {
                            m.device_id == v
                                && !self
                                    .floor_players()
                                    .iter()
                                    .any(|p| p.id != id && p.mic.as_ref().is_some_and(|b| b.conflicts_with(&m.clone().into())))
                        }
                    })
                    .ok_or_else(disconnected)?;
                self.set_mic(id, Some(mic))
            }
            ("room_gain", Value::Step(v)) => self.set_input_gain_db(id, v as f64 / 2. - 40.),
            ("room_gate", Value::Step(v)) => self.set_gate_db(id, v as f64 - 70.),
            ("room_mix", Value::Step(v)) => {
                self.set_mix_gain(id, if v <= 100 { v as f64 / 100. } else { 10_f64.powf((v - 100) as f64 / 40.) })
            }
            ("room_delay", Value::Step(v)) if v <= 500 => self.inner.change(|s| {
                let key = s.outputs.game_key().to_owned();
                let later = s.player(id)?.mic.as_ref().map_or(0., |m| self.inner.backend.input_access(&m.device_id).later_ms());
                let total = (v as f64 + s.outputs.game_latency_ms() - later).max(0.);
                s.update(&self.inner, id, |p| *p = p.clone().with_calibration(&key, total))
            }),
            ("room_mics_off_tonight", Value::On(off)) => self.set_active(id, !off),
            ("room_mics_calibrate", Value::Press) => self.calibrate(id),
            ("room_mics_forget", Value::Press) if id > PlayerConfig::ALWAYS_THERE => self.remove_player(id),
            ("room_mics_forget", Value::Press) => {
                self.set_mic(id, None)?;
                self.inner.change(|s| s.update(&self.inner, id, |p| *p = PlayerConfig::new(id)))?;
                self.set_active(id, true)
            }
            _ => Err(disconnected().into()),
        }
    }
}
