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
        let mut sound = room::sound(out.latency_ms as usize, false, volumes.map(|v| (100. * v).round() as usize));
        // mpv's video delay is not exposed yet.
        sound.rows.retain(|row| row.id != "room_hold");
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
        let mut pages = vec![self.desk.microphone_settings(d.difficulty), sound, game];
        for page in
            [Page::Video, Page::Songs, Page::Online, Page::Phones, Page::Making, Page::Language, Page::Shortcuts, Page::Log]
        {
            pages.push(Section {
                page,
                rows: vec![Row {
                    id: "room_tv".into(),
                    label: "sofa.room_tv".into(),
                    disabled: false,
                    control: Control::Button { confirm: false },
                }],
            });
        }
        pages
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
