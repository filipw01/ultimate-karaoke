//! Settings available at the TV and from a phone. Network edits are checked against the current rows.
use crate::{
    desk::AudioDesk,
    ports::Channel,
    stage::{GameDefaults, Stage},
};
use uk_core::game::{Difficulty, LyricsHiding};
use uk_songbook::{
    GameSwitches,
    room::{self, Control, Page, Refused, Row, Section, Value},
};

pub struct Room<'a> {
    pub desk: &'a AudioDesk,
    pub stage: &'a Stage,
    pub defaults: &'a GameDefaults,
    pub between_enabled: bool,
}

impl Room<'_> {
    pub fn sections(&self) -> Vec<Section> {
        let out = self.desk.view().output;
        let d = self.defaults;
        let volumes = [out.game.gain, d.music, d.vocals, d.voices, if self.between_enabled { d.between } else { 0. }];
        let mut sound = room::sound(out.latency_ms as usize, d.hold_picture, volumes.map(|v| (100. * v).round() as usize));
        let outputs: Vec<_> = out.options.iter().map(|o| o.key.clone()).collect();
        sound.rows.extend(room::output(&out.game.key, &outputs, None));
        let hidden = self.stage.hidden();
        let view = self.stage.view();
        let game = room::game(
            view.lyrics_hiding,
            view.speed_round,
            GameSwitches {
                notes_hidden: hidden.notes,
                points_hidden: hidden.points,
                volume: out.game.gain,
                keep: self.stage.keep(),
            },
        );
        vec![self.desk.microphone_settings(d.difficulty), sound, game]
    }

    pub fn change(&self, page: Page, key: &str, value: Value) -> Result<GameDefaults, Refused> {
        let allowed =
            self.sections().iter().filter(|s| s.page == page).flat_map(|s| &s.rows).any(|r| r.id == key && r.accepts(&value));
        if !allowed {
            return Err(Refused::Changed);
        }
        let mut next = self.defaults.clone();
        let percent = |v: usize| v as f64 / 100.;
        match (key, value) {
            ("room_default", Value::Text(v)) => {
                next.difficulty = match v.as_str() {
                    "Easy" => Difficulty::Easy,
                    "Medium" => Difficulty::Medium,
                    "Hard" => Difficulty::Hard,
                    _ => return Err(Refused::Changed),
                }
            }
            ("room_hold", Value::On(on)) => next.hold_picture = on,
            ("room_latency", Value::Step(v)) => self.desk.set_latency_ms((v * 5) as f64).map_err(|_| Refused::Failed)?,
            ("vol_all", Value::Step(v)) => self.desk.set_volume(Channel::Game, percent(v)).map_err(|_| Refused::Failed)?,
            ("vol_music", Value::Step(v)) => next.music = percent(v),
            ("vol_original", Value::Step(v)) => next.vocals = percent(v),
            ("vol_voices", Value::Step(v)) => next.voices = percent(v),
            ("room_between", Value::Step(v)) => next.between = percent(v),
            ("room_sound_output", Value::Text(v)) => self.desk.choose_output(Channel::Game, &v).map_err(|_| Refused::Failed)?,
            ("room_mics_refresh", Value::Press) => self.desk.refresh_devices().map_err(|_| Refused::Failed)?,
            ("hide_notes", Value::On(v)) => self.stage.set_hide_notes(v),
            ("hide_points", Value::On(v)) => self.stage.set_hide_points(v),
            ("hide_words", Value::Step(v)) => {
                self.stage.set_lyrics_hiding(LyricsHiding::from_step(v as u8).ok_or(Refused::Changed)?)
            }
            ("speed_round", Value::On(v)) => self.stage.set_speed_round(v),
            (_, v) if page == Page::Microphones => self.desk.change_mic_setting(key, v).map_err(|_| Refused::Failed)?,
            _ => return Err(Refused::Changed),
        }
        Ok(next)
    }
}

/// Only the settings offered on a phone. Local file names, account names and credentials stay on the TV.
pub struct House {
    pub reduce_effects: bool,
    pub can_scan: bool,
    pub usdb: bool,
    pub pin: bool,
    pub backups: bool,
    pub polish: bool,
}

impl House {
    pub fn sections(&self) -> Vec<Section> {
        let section = |page, id: &str, control| Section {
            page,
            rows: vec![Row {
                id: id.into(),
                label: format!("sofa.{id}"),
                disabled: page == Page::Songs && !self.can_scan,
                control,
            }],
        };
        let switch = |value| Control::Switch { value };
        let language = Control::Select {
            value: if self.polish { "Polski" } else { "English" }.into(),
            choices: ["English", "Polski"].map(|value| room::Choice { value: value.into(), key: None }).to_vec(),
        };
        vec![
            section(Page::Video, "room_effects", switch(self.reduce_effects)),
            section(Page::Songs, "room_rescan", Control::Button { confirm: false }),
            section(Page::Online, "room_usdb", switch(self.usdb)),
            section(Page::Phones, "room_pin", switch(self.pin)),
            section(Page::Making, "room_backups", switch(self.backups)),
            section(Page::Language, "language", language),
            section(Page::Shortcuts, "room_pause_key", Control::Info { text: "Esc".into() }),
            section(Page::Log, "room_show_log", Control::Button { confirm: true }),
        ]
    }

    pub fn validate(&self, page: Page, id: &str, value: &Value) -> Result<(), Refused> {
        self.sections()
            .iter()
            .filter(|s| s.page == page)
            .flat_map(|s| &s.rows)
            .any(|row| row.id == id && row.accepts(value))
            .then_some(())
            .ok_or(Refused::Changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phone_edits_require_an_enabled_row_and_an_offered_value() {
        let house = House { reduce_effects: true, can_scan: false, usdb: false, pin: true, backups: false, polish: true };
        assert_eq!(house.sections().len(), 8);
        assert!(house.validate(Page::Songs, "room_rescan", &Value::Press).is_err());
        assert!(house.validate(Page::Video, "room_pin", &Value::On(true)).is_err());
        assert!(house.validate(Page::Phones, "room_pin", &Value::On(false)).is_ok());
        assert!(house.validate(Page::Language, "language", &Value::Text("English".into())).is_ok());
        assert!(house.validate(Page::Language, "language", &Value::Text("other".into())).is_err());
        assert!(house.validate(Page::Shortcuts, "room_pause_key", &Value::Text("R".into())).is_err());
    }
}
