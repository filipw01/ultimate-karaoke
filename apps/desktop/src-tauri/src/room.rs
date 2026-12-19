//! Commands specific to the TV stay local. Both screens share the Room validation and storage path.
use crate::{
    commands::{Answer, away},
    desktop::{Desktop, lock, send},
    sound::{set_music, sound},
    tv::{PhoneAsked, TvAction},
};
use tauri::{AppHandle, Emitter, Manager};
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
            let next = room(&defaults).change(page, &id, value)?;
            if matches!(id.as_str(), "room_hold" | "room_default" | "vol_music" | "vol_original" | "vol_voices" | "room_between")
            {
                save(app, desktop, next.clone()).map_err(|_| Refused::Failed)?;
                match id.as_str() {
                    "room_hold" => s.show.stage.hold_picture(next.hold_picture),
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
            Request::Change { page: Page::Microphones, id, value: Value::On(on) } if id == "manual" || id == "ask" => {
                let mut defaults = lock(&desktop.party).defaults.clone();
                if id == "manual" {
                    defaults.manual_start = on;
                } else {
                    defaults.ask_new_mic = on;
                }
                save(app, desktop, defaults)?;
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

const BACKUPS: &str = "editor.backups";

fn backups(app: &AppHandle) -> serde_json::Value {
    crate::creator::editor_setting(app.state(), BACKUPS.into())
        .and_then(|value| serde_json::from_str::<serde_json::Value>(&value).ok())
        .filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::json!({"auto":true,"everyMin":10}))
}

fn house(app: &AppHandle) -> uk_app::room::House {
    let desktop = app.state::<Desktop>();
    let settings = desktop.document();
    uk_app::room::House {
        reduce_effects: settings.reduce_effects,
        can_scan: desktop.library.sources().iter().any(|source| source.enabled && source.path.is_some()),
        usdb: desktop.library.usdb_enabled(),
        pin: crate::songbook::songbook(app.clone()).is_some_and(|s| s.status.pin_enabled),
        backups: backups(app)["auto"].as_bool().unwrap_or(true),
        polish: settings.language.as_deref() == Some("pl"),
    }
}

async fn apply(app: &AppHandle, id: &str, value: Value) -> Answer<()> {
    use crate::{commands, creator, songbook, system, usdb_commands};
    match (id, value) {
        ("room_effects", Value::On(on)) => {
            let mut settings = app.state::<Desktop>().settings();
            settings.reduce_effects = on;
            commands::save_settings(app.clone(), app.state(), settings)?;
        }
        ("room_rescan", Value::Press) => {
            let sources = app.state::<Desktop>().library.sources();
            for source in sources.iter().filter(|s| s.enabled && s.path.is_some()) {
                commands::rescan_source(app.clone(), source.id.clone()).await?;
            }
        }
        ("room_usdb", Value::On(on)) => usdb_commands::set_usdb_enabled(app.clone(), on).await?,
        ("room_pin", Value::On(on)) => songbook::switch_songbook(app.clone(), songbook::SongbookSwitch::Pin, on).await?,
        ("room_backups", Value::On(on)) => {
            let mut rule = backups(app);
            rule["auto"] = on.into();
            creator::save_editor_setting(app.state(), BACKUPS.into(), rule.to_string())?;
        }
        ("language", Value::Text(value)) => {
            let code = if value == "Polski" { "pl" } else { "en" };
            commands::choose_language(app.state(), code.into())?;
        }
        ("room_show_log", Value::Press) => system::open_todays_log(app.clone()).await?,
        _ => return Err("unavailable setting".into()),
    }
    app.emit("room-changed", id).map_err(|error| error.to_string())
}

pub async fn phone(app: AppHandle, request: Request) -> Result<Vec<Section>, Refused> {
    let request = match request {
        Request::Change { page, id, value } if !matches!(page, Page::Microphones | Page::Sound | Page::Game) => {
            house(&app).validate(page, &id, &value)?;
            apply(&app, &id, value).await.map_err(|_| Refused::Failed)?;
            Request::Read
        }
        other => other,
    };
    away(app, move |app, desktop| {
        let mut pages = self::request(app, desktop, request)?;
        pages.extend(house(app).sections());
        Ok(pages)
    })
    .await
    .map_err(|_| Refused::Failed)?
}
