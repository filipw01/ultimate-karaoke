//! Messages from Rust to the page: a typed channel, a raw channel and an event.

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::ipc::{Channel, Response};
use tauri_specta::Event;

use crate::core_now_us;

/// About what the app would send: the playback clock. `pad` makes a message as large as a test needs.
#[derive(Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ClockMessage {
    pub seq: u32,
    pub core_us: f64,
    pub position_ms: f64,
    pub speed: f32,
    pub pad: String,
}

#[derive(Clone, Serialize, Deserialize, specta::Type, Event)]
#[serde(rename_all = "camelCase")]
pub struct ClockEvent {
    pub seq: u32,
    pub core_us: f64,
    pub position_ms: f64,
}

/// What the sending side saw.
#[derive(Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SendStats {
    pub count: u32,
    pub send_us_mean: f64,
    pub send_us_p99: f64,
    pub send_us_max: f64,
    pub total_ms: f64,
}

#[tauri::command]
pub fn ping() -> f64 {
    core_now_us()
}

fn paced(hz: f64, seconds: f64, mut send: impl FnMut(u32) -> Result<(), String>) -> Result<SendStats, String> {
    let start = Instant::now();
    let count = (hz * seconds) as u32;
    let mut costs = Vec::with_capacity(count as usize);
    for seq in 0..count {
        let due = Duration::from_secs_f64(f64::from(seq) / hz);
        if let Some(wait) = due.checked_sub(start.elapsed()) {
            std::thread::sleep(wait);
        }
        let before = Instant::now();
        send(seq)?;
        costs.push(before.elapsed().as_secs_f64() * 1e6);
    }
    Ok(stats(costs, start))
}

fn stats(mut costs: Vec<f64>, start: Instant) -> SendStats {
    costs.sort_by(f64::total_cmp);
    let n = costs.len().max(1);
    SendStats {
        count: costs.len() as u32,
        send_us_mean: costs.iter().sum::<f64>() / n as f64,
        send_us_p99: costs.get((n * 99) / 100).copied().unwrap_or(0.0),
        send_us_max: costs.last().copied().unwrap_or(0.0),
        total_ms: start.elapsed().as_secs_f64() * 1e3,
    }
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

fn clock(seq: u32, hz: f64, pad: usize) -> ClockMessage {
    ClockMessage {
        seq,
        core_us: core_now_us(),
        position_ms: f64::from(seq) * 1000.0 / hz,
        speed: 1.0,
        pad: "x".repeat(pad),
    }
}

#[tauri::command]
pub async fn stream_channel(
    on_clock: Channel<ClockMessage>,
    hz: f64,
    seconds: f64,
    pad: u32,
) -> Result<SendStats, String> {
    blocking(move || {
        paced(hz, seconds, |seq| on_clock.send(clock(seq, hz, pad as usize)).map_err(|e| e.to_string()))
    })
    .await
}

/// The same numbers as little-endian bytes: seq f64, core_us f64, position_ms f64, speed f64, then padding.
#[tauri::command]
pub async fn stream_raw(
    on_bytes: Channel<Response>,
    hz: f64,
    seconds: f64,
    pad: u32,
) -> Result<SendStats, String> {
    blocking(move || {
        paced(hz, seconds, |seq| {
            let mut bytes = Vec::with_capacity(32 + pad as usize);
            for value in [f64::from(seq), core_now_us(), f64::from(seq) * 1000.0 / hz, 1.0] {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
            bytes.resize(32 + pad as usize, 0);
            on_bytes.send(Response::new(bytes)).map_err(|e| e.to_string())
        })
    })
    .await
}

#[tauri::command]
pub async fn stream_events(app: tauri::AppHandle, hz: f64, seconds: f64) -> Result<SendStats, String> {
    blocking(move || {
        paced(hz, seconds, |seq| {
            ClockEvent { seq, core_us: core_now_us(), position_ms: f64::from(seq) * 1000.0 / hz }
                .emit(&app)
                .map_err(|e| e.to_string())
        })
    })
    .await
}

/// As fast as possible: the upper limit of the bridge.
#[tauri::command]
pub async fn flood_channel(on_clock: Channel<ClockMessage>, count: u32, pad: u32) -> Result<SendStats, String> {
    blocking(move || {
        let start = Instant::now();
        let mut costs = Vec::with_capacity(count as usize);
        for seq in 0..count {
            let before = Instant::now();
            on_clock.send(clock(seq, 60.0, pad as usize)).map_err(|e| e.to_string())?;
            costs.push(before.elapsed().as_secs_f64() * 1e6);
        }
        Ok(stats(costs, start))
    })
    .await
}
