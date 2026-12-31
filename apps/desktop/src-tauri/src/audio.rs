//! Microphones and outputs: the commands of the Audio Input and Audio Output panels over `show.desk`, and the levels that
//! the meters of every panel and player draw.

// One line for each command, most of which answer nothing
#![allow(clippy::unit_arg)]

use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager, State, ipc::Channel as PageChannel};
use tauri_specta::Event;
use uk_app::desk::{AudioDesk, AudioView, Meter, Mic};
use uk_songbook::room::{CheckReply, MicCheck, Refused};

use crate::commands::{Answer, away};
use crate::desktop::lock;
use crate::mirrors::{Difficulty, OutputChannel};
use crate::sound::{Sound, sound};

/// The microphones, the outputs or what is set there are other ones.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct AudioChanged(pub AudioView);

/// Calls the desk away from the window's thread: some calls take seconds.
async fn desk<T: Send + 'static>(app: AppHandle, call: impl FnOnce(&AudioDesk) -> T + Send + 'static) -> Answer<T> {
    away(app, |app, _| sound(app).map(|sound| call(&sound.show.desk))).await?
}

#[tauri::command]
pub async fn audio_view(app: AppHandle) -> Answer<AudioView> {
    desk(app, AudioDesk::view).await
}

/// The panels call these while a knob is dragged; `change` names the knob.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Type)]
pub enum PlayerKnob {
    InputGainDb,
    GateDb,
    /// 0 to 1.
    MixGain,
}

#[tauri::command]
pub async fn set_mic(app: AppHandle, player_id: i32, mic: Option<Mic>) -> Answer<()> {
    desk(app, move |desk| desk.set_mic(player_id, mic)).await?
}

/// A fifth to eighth microphone; the answer is its number.
#[tauri::command]
pub async fn add_player(app: AppHandle) -> Answer<i32> {
    desk(app, AudioDesk::add_player).await?
}

/// Only one that was added.
#[tauri::command]
pub async fn remove_player(app: AppHandle, player_id: i32) -> Answer<()> {
    desk(app, move |desk| desk.remove_player(player_id)).await?
}

#[tauri::command]
pub async fn set_player_difficulty(app: AppHandle, player_id: i32, difficulty: Difficulty) -> Answer<()> {
    desk(app, move |desk| desk.set_difficulty(player_id, difficulty.into())).await?
}

#[tauri::command]
pub async fn turn_player_knob(app: AppHandle, player_id: i32, knob: PlayerKnob, to: f64) -> Answer<()> {
    desk(app, move |desk| match knob {
        PlayerKnob::InputGainDb => desk.set_input_gain_db(player_id, to),
        PlayerKnob::GateDb => desk.set_gate_db(player_id, to),
        PlayerKnob::MixGain => desk.set_mix_gain(player_id, to),
    })
    .await?
}

#[tauri::command]
pub async fn set_mix_muted(app: AppHandle, player_id: i32, muted: bool) -> Answer<()> {
    desk(app, move |desk| desk.set_mix_muted(player_id, muted)).await?
}

/// Exactly these are open then.
#[tauri::command]
pub async fn test_mics(app: AppHandle, players: Vec<i32>) -> Answer<()> {
    desk(app, move |desk| desk.testing(&players, true)).await
}

#[tauri::command]
pub async fn stop_mic_tests(app: AppHandle) -> Answer<()> {
    desk(app, AudioDesk::stop_tests).await
}

#[tauri::command]
pub async fn refresh_devices(app: AppHandle) -> Answer<()> {
    desk(app, AudioDesk::refresh_devices).await?
}

pub async fn check(app: AppHandle, request: MicCheck) -> Result<CheckReply, Refused> {
    away(app, move |app, _| {
        let s = sound(app).map_err(|_| Refused::Busy)?;
        let _quiet = matches!(request, MicCheck::Measure { .. }).then(|| s.music.hold());
        s.show.desk.mic_check(request)
    })
    .await
    .map_err(|_| Refused::Failed)?
}

#[tauri::command]
pub async fn mic_check(app: AppHandle, request: String) -> Answer<String> {
    let request = serde_json::from_str(&request).map_err(|e| e.to_string())?;
    let result = check(app, request)
        .await
        .map_err(|code| serde_json::to_value(code).unwrap_or_default().as_str().unwrap_or("failed").to_string())?;
    serde_json::to_string(&result).map_err(|e| e.to_string())
}

/// Takes about ten seconds; how it goes is in the view. The room is silent meanwhile: the microphone listens for a tone.
#[tauri::command]
pub async fn calibrate(app: AppHandle, player_id: i32) -> Answer<()> {
    away(app, move |app, _| {
        let sound = sound(app)?;
        let _silence = sound.music.hold();
        sound.show.desk.calibrate(player_id)
    })
    .await?
}

/// All that are plugged in, one after the other. The answer names those that failed.
#[tauri::command]
pub async fn calibrate_all(app: AppHandle) -> Answer<()> {
    away(app, move |app, _| {
        let sound = sound(app)?;
        let _silence = sound.music.hold();
        sound.show.desk.calibrate_all()
    })
    .await?
}

#[tauri::command]
pub async fn stop_calibration(app: AppHandle) -> Answer<()> {
    desk(app, AudioDesk::stop_calibration).await
}

#[tauri::command]
pub async fn choose_output(app: AppHandle, channel: OutputChannel, key: String) -> Answer<()> {
    desk(app, move |desk| desk.choose_output(channel.into(), &key)).await?
}

/// 0 to 1.
#[tauri::command]
pub async fn set_volume(app: AppHandle, channel: OutputChannel, gain: f64) -> Answer<()> {
    desk(app, move |desk| desk.set_volume(channel.into(), gain)).await?
}

#[tauri::command]
pub async fn set_output_latency(app: AppHandle, ms: f64) -> Answer<()> {
    desk(app, move |desk| desk.set_latency_ms(ms)).await?
}

#[tauri::command]
pub async fn start_sync_test(app: AppHandle) -> Answer<()> {
    desk(app, AudioDesk::start_sync_test).await?
}

#[tauri::command]
pub async fn stop_sync_test(app: AppHandle) -> Answer<()> {
    desk(app, AudioDesk::stop_sync_test).await
}

// --- Levels ---

/// What is heard and sung now, for the meters: 0 to 1 each (RMS), before the volumes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Type)]
pub struct Levels {
    pub song: f64,
    /// The open microphones.
    pub mics: Vec<Meter>,
}

const EVERY: Duration = Duration::from_millis(50);
/// The desk tells the meters as long as a microphone is open; after the last one nothing comes.
const MIC_IS_CLOSED: Duration = Duration::from_millis(200);

#[derive(Default)]
pub struct LevelMeters {
    mics: Mutex<Option<(Instant, Vec<Meter>)>>,
    /// The page listens: to one channel, the newest.
    page: Mutex<Option<PageChannel<Levels>>>,
}

impl LevelMeters {
    pub fn heard(&self, meters: Vec<Meter>) {
        *lock(&self.mics) = Some((Instant::now(), meters));
    }

    fn mics(&self) -> Vec<Meter> {
        let mics = lock(&self.mics);
        mics.as_ref().filter(|(at, _)| at.elapsed() < MIC_IS_CLOSED).map(|(_, meters)| meters.clone()).unwrap_or_default()
    }
}

/// 20 messages a second while something is heard, until [`stop_levels`]. The page asks while it shows a meter.
#[tauri::command]
pub fn listen_to_levels(app: AppHandle, meters: State<LevelMeters>, channel: PageChannel<Levels>) {
    let was_running = lock(&meters.page).replace(channel).is_some();
    if was_running {
        return;
    }
    thread::spawn(move || {
        let meters = app.state::<LevelMeters>();
        let mut told = None;
        loop {
            let levels = match sound(&app) {
                Ok(sound) => read(&sound, meters.mics()),
                Err(_) => Levels::default(),
            };
            {
                let mut page = meters.page.lock().unwrap_or_else(PoisonError::into_inner);
                let Some(channel) = page.as_ref() else { return };
                // Silence is told once
                if told.as_ref() != Some(&levels) && channel.send(levels.clone()).is_err() {
                    *page = None;
                    return;
                }
            }
            told = Some(levels);
            thread::sleep(EVERY);
        }
    });
}

fn read(sound: &Sound, mics: Vec<Meter>) -> Levels {
    Levels { song: sound.playback.level_rms(), mics }
}

#[tauri::command]
pub fn stop_levels(meters: State<LevelMeters>) {
    *lock(&meters.page) = None;
}
