//! Commands specific to the TV stay local. Both screens share the Room validation and storage path.
use crate::{
    commands::{Answer, away},
    desktop::{Desktop, lock, send},
    sound::{set_music, sound},
    tv::{PhoneAsked, TvAction},
};
use tauri::AppHandle;
use uk_app::{room::Room, stage::GameDefaults};
use uk_songbook::room::{Page, Refused, Request, Section, Value};
use uk_store::documents::Document;

fn save(app: &AppHandle, desktop: &Desktop, next: GameDefaults) -> Answer<()> {
    next.save(&desktop.store).map_err(|e| e.to_string())?;
    desktop.change_party(app, |party| {
        party.defaults = next;
        Ok(())
    })
}

pub fn request(app: &AppHandle, desktop: &Desktop, request: Request) -> Result<Vec<Section>, Refused> {
    let s = sound(app).map_err(|_| Refused::Busy)?;
    let defaults = lock(&desktop.party).defaults.clone();
    let room = |d| Room { desk: &s.show.desk, stage: &s.show.stage, defaults: d, between_enabled: s.music.view().is_enabled };
    match request {
        Request::Read => (),
        Request::OpenTv => {
            if s.show.desk.view().input.in_song {
                return Err(Refused::Busy);
            }
            send(app, PhoneAsked(TvAction::Settings));
        }
        Request::Change { page, id, value } => {
            if id == "room_tv"
                && matches!(value, Value::Press)
                && room(&defaults).sections().iter().any(|s| s.page == page && s.rows.iter().any(|row| row.id == id))
            {
                return self::request(app, desktop, Request::OpenTv);
            }
            let next = room(&defaults).change(page, &id, value)?;
            if matches!(id.as_str(), "room_default" | "vol_music" | "vol_original" | "vol_voices" | "room_between") {
                save(app, desktop, next.clone()).map_err(|_| Refused::Failed)?;
                match id.as_str() {
                    "vol_music" | "vol_original" => s.playback.starting_gains(next.vocals, next.music),
                    "vol_voices" => s.show.desk.voices_gain(next.voices),
                    "room_between" => {
                        s.media.between_gain(s.show.desk.view().output.game.gain, next.between);
                        set_music(desktop, &s, next.between > 0.).map_err(|_| Refused::Failed)?;
                    }
                    _ => (),
                }
                return Ok(Room {
                    desk: &s.show.desk,
                    stage: &s.show.stage,
                    defaults: &next,
                    between_enabled: s.music.view().is_enabled,
                }
                .sections());
            }
        }
    }
    Ok(room(&defaults).sections())
}

#[tauri::command]
pub async fn room_settings(app: AppHandle, request_json: String) -> Answer<String> {
    away(app, move |app, desktop| {
        let request: Request = serde_json::from_str(&request_json).map_err(|e| e.to_string())?;
        let Ok(s) = sound(app) else {
            if matches!(request, Request::Read) {
                return Ok(serde_json::json!({
                    "players": [], "heard": null, "defaults": lock(&desktop.party).defaults.clone(),
                    "between": false, "notes": false, "points": false, "speed": false, "hiding": 0
                })
                .to_string());
            }
            return Err(uk_core::localization::text::get("sofa.room_failed", "Could not apply this setting."));
        };
        let desk = &s.show.desk;
        match request {
            Request::Change { page, id, value: Value::On(on) }
                if matches!((page, id.as_str()), (Page::Microphones, "manual" | "ask") | (Page::Sound, "hold")) =>
            {
                let mut defaults = lock(&desktop.party).defaults.clone();
                match id.as_str() {
                    "manual" => defaults.manual_start = on,
                    "ask" => defaults.ask_new_mic = on,
                    _ => defaults.hold_picture = on,
                }
                save(app, desktop, defaults)?;
                if id == "hold" {
                    s.show.stage.hold_picture(on);
                }
            }
            Request::Change { page: Page::Microphones, id, value: Value::Step(v) } if id == "heard" || id == "copy" => {
                let slot = i32::try_from(v).map_err(|e| e.to_string())?;
                if id == "heard" {
                    desk.set_heard((slot != 0).then_some(slot))?;
                } else {
                    desk.copy_loudness(slot)?;
                }
            }
            other => request_inner(app, desktop, other)?,
        }
        let players: Vec<_> = desk
            .floor_players()
            .into_iter()
            .map(|p| {
                serde_json::json!({
                    "id": p.id,
                    "connected": p.mic.as_ref().is_some_and(|m| desk.connected_input(&m.device_id)),
                    "name": p.mic_label(),
                    "color": p.mic_color().key(),
                    "mark": p.mark,
                })
            })
            .collect();
        let defaults = lock(&desktop.party).defaults.clone();
        let stage = s.show.stage.view();
        let hidden = s.show.stage.hidden();
        Ok(serde_json::json!({
            "players": players, "heard": desk.heard_id(), "defaults": defaults,
            "between": s.music.view().is_enabled, "notes": hidden.notes, "points": hidden.points,
            "speed": stage.speed_round, "hiding": stage.lyrics_hiding.step()
        })
        .to_string())
    })
    .await?
}

fn request_inner(app: &AppHandle, desktop: &Desktop, req: Request) -> Answer<()> {
    request(app, desktop, req)
        .map(|_| ())
        .map_err(|_| uk_core::localization::text::get("sofa.room_failed", "Could not apply this setting."))
}
