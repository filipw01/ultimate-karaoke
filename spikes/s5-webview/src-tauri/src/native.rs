//! What the toolkit sees, next to what the page sees: painted frames, key events, processor time.

use std::{collections::BTreeMap, sync::Mutex};

use serde::Serialize;
use tauri::{Manager, State, WebviewWindow};

use crate::core_now_us;

/// Filled by GTK signal handlers on the web view widget.
#[derive(Default)]
pub struct Recorder {
    draws_us: Vec<f64>,
    keys: Vec<NativeKey>,
}

#[derive(Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct NativeKey {
    /// `press` or `release`.
    pub kind: String,
    pub key: String,
    /// The event's own time stamp, in milliseconds.
    pub event_ms: u32,
    pub core_us: f64,
    /// True for an event another program sent through the display server (X11 only).
    pub send_event: bool,
}

/// Times at which the window painted the web view, as seen by GTK.
#[derive(Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct DrawStats {
    pub count: u32,
    pub intervals_ms: Vec<f32>,
}

#[derive(Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Environment {
    pub webkit: String,
    pub gtk: String,
    pub display: String,
    pub refresh_hz: f64,
    pub scale: i32,
    pub hardware_acceleration: String,
    pub variables: BTreeMap<String, String>,
}

fn visible_variables() -> BTreeMap<String, String> {
    std::env::vars()
        .filter(|(k, _)| {
            ["WEBKIT_", "GDK_", "GTK_", "DRI_PRIME", "MESA_", "XMODIFIERS", "LIBGL", "S5_"].iter().any(|p| k.starts_with(p))
        })
        .collect()
}

#[cfg(target_os = "linux")]
mod imp {
    use super::*;
    use gtk::{gdk, glib, glib::object::ObjectType, prelude::*};
    use webkit2gtk::{SettingsExt, SnapshotOptions, SnapshotRegion, WebViewExt};

    /// `S5_FEATURES="SomeFeature=1,Other=0"` switches WebKit features; `S5_FEATURES=list` prints them all.
    ///
    /// The `webkit2gtk` crate does not cover this part of WebKit (2.42), so the functions are declared here.
    fn apply_features(view: &webkit2gtk::WebView) {
        use std::ffi::{CStr, c_char, c_int, c_void};
        unsafe extern "C" {
            fn webkit_settings_get_all_features() -> *mut c_void;
            fn webkit_feature_list_get_length(list: *mut c_void) -> usize;
            fn webkit_feature_list_get(list: *mut c_void, index: usize) -> *mut c_void;
            fn webkit_feature_list_unref(list: *mut c_void);
            fn webkit_feature_get_identifier(feature: *mut c_void) -> *const c_char;
            fn webkit_settings_get_feature_enabled(settings: *mut c_void, feature: *mut c_void) -> c_int;
            fn webkit_settings_set_feature_enabled(settings: *mut c_void, feature: *mut c_void, enabled: c_int);
        }
        let Ok(wanted) = std::env::var("S5_FEATURES") else { return };
        let Some(settings) = WebViewExt::settings(view) else { return };
        let settings: *mut c_void = settings.as_ptr().cast();
        // SAFETY: called on the GTK main thread; the list lives until unref, its strings as long as the list.
        unsafe {
            let list = webkit_settings_get_all_features();
            for i in 0..webkit_feature_list_get_length(list) {
                let feature = webkit_feature_list_get(list, i);
                let id = CStr::from_ptr(webkit_feature_get_identifier(feature)).to_string_lossy();
                if wanted == "list" {
                    println!("[feature] {id} = {}", webkit_settings_get_feature_enabled(settings, feature) != 0);
                }
                for (name, value) in wanted.split(',').filter_map(|w| w.split_once('=')) {
                    if name == id {
                        webkit_settings_set_feature_enabled(settings, feature, c_int::from(value == "1"));
                        println!("[feature] {id} set to {value}");
                    }
                }
            }
            webkit_feature_list_unref(list);
        }
    }

    pub fn watch(window: &WebviewWindow) {
        let handle = window.app_handle().clone();
        let _ = window.with_webview(move |webview| {
            let view = webview.inner();
            apply_features(&view);
            let for_draw = handle.clone();
            view.connect_draw(move |_, _| {
                if let Ok(mut r) = for_draw.state::<Mutex<Recorder>>().lock() {
                    r.draws_us.push(core_now_us());
                }
                glib::Propagation::Proceed
            });
            let note = move |kind: &'static str| {
                let handle = handle.clone();
                move |_: &_, event: &gdk::EventKey| {
                    let key = NativeKey {
                        kind: kind.into(),
                        key: event.keyval().name().map(Into::into).unwrap_or_default(),
                        event_ms: event.time(),
                        core_us: core_now_us(),
                        send_event: event.is_send_event(),
                    };
                    if let Ok(mut r) = handle.state::<Mutex<Recorder>>().lock() {
                        r.keys.push(key);
                    }
                    glib::Propagation::Proceed
                }
            };
            view.connect_key_press_event(note("press"));
            view.connect_key_release_event(note("release"));
        });
    }

    pub fn environment(window: &WebviewWindow) -> Environment {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = window.with_webview(move |webview| {
            let view = webview.inner();
            let display = view.display();
            let monitor = view.window().and_then(|w| display.monitor_at_window(&w));
            let _ = tx.send(Environment {
                webkit: tauri::webview_version().unwrap_or_default(),
                gtk: format!("{}.{}.{}", gtk::major_version(), gtk::minor_version(), gtk::micro_version()),
                display: display.type_().name().into(),
                refresh_hz: monitor.map(|m| f64::from(m.refresh_rate()) / 1000.0).unwrap_or(0.0),
                scale: view.scale_factor(),
                hardware_acceleration: WebViewExt::settings(&view)
                    .map(|s| format!("{:?}", s.hardware_acceleration_policy()))
                    .unwrap_or_default(),
                variables: visible_variables(),
            });
        });
        rx.recv_timeout(std::time::Duration::from_secs(5)).expect("the web view answers")
    }

    pub fn snapshot(window: &WebviewWindow, path: std::path::PathBuf) {
        let _ = window.with_webview(move |webview| {
            webview.inner().snapshot(
                SnapshotRegion::Visible,
                SnapshotOptions::TRANSPARENT_BACKGROUND,
                None::<&gtk::gio::Cancellable>,
                move |result| match result.map(|surface| cairo::ImageSurface::try_from(surface)) {
                    Ok(Ok(image)) => {
                        if let Ok(mut file) = std::fs::File::create(&path) {
                            let _ = image.write_to_png(&mut file);
                            println!("[snapshot] {}", path.display());
                        }
                    }
                    other => eprintln!("[snapshot] failed: {:?}", other.map(|_| ())),
                },
            );
        });
    }
}

#[cfg(not(target_os = "linux"))]
mod imp {
    use super::*;
    pub fn watch(_: &WebviewWindow) {}
    pub fn environment(_: &WebviewWindow) -> Environment {
        Environment {
            webkit: tauri::webview_version().unwrap_or_default(),
            gtk: String::new(),
            display: std::env::consts::OS.into(),
            refresh_hz: 0.0,
            scale: 1,
            hardware_acceleration: String::new(),
            variables: visible_variables(),
        }
    }
    pub fn snapshot(_: &WebviewWindow, _: std::path::PathBuf) {}
}

pub use imp::watch;

#[tauri::command]
pub async fn environment(window: WebviewWindow) -> Environment {
    imp::environment(&window)
}

/// The frames painted since the last call.
#[tauri::command]
pub fn draw_stats(recorder: State<'_, Mutex<Recorder>>) -> DrawStats {
    let draws = std::mem::take(&mut recorder.lock().expect("recorder").draws_us);
    DrawStats {
        count: draws.len() as u32,
        intervals_ms: draws.windows(2).map(|w| ((w[1] - w[0]) / 1000.0) as f32).collect(),
    }
}

/// The key events GTK delivered since the last call.
#[tauri::command]
pub fn native_keys(recorder: State<'_, Mutex<Recorder>>) -> Vec<NativeKey> {
    std::mem::take(&mut recorder.lock().expect("recorder").keys)
}

#[tauri::command]
pub fn snapshot(window: WebviewWindow, app: State<'_, crate::App>, name: String) {
    imp::snapshot(&window, app.out_dir.join(format!("{name}.png")));
}

/// Processor time and graphics time used so far by this process and its web processes, in milliseconds. Keys are
/// `<process> cpu` and `<process> gpu <device>`.
#[tauri::command]
pub fn cpu_times() -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    let me = std::process::id();
    for entry in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Ok(stat) = std::fs::read_to_string(entry.path().join("stat")) else { continue };
        let Some((head, tail)) = stat.rsplit_once(')') else { continue };
        let Some((pid, name)) = head.split_once(" (") else { continue };
        let fields: Vec<&str> = tail.split_whitespace().collect();
        let parent: u32 = fields.get(1).and_then(|f| f.parse().ok()).unwrap_or(0);
        if pid.parse() != Ok(me) && parent != me {
            continue;
        }
        let ticks: f64 = [11, 12].iter().filter_map(|i| fields.get(*i)?.parse::<f64>().ok()).sum();
        *out.entry(format!("{name} cpu")).or_insert(0.0) += ticks * 10.0; // 100 ticks per second
        for (device, ms) in gpu_times(&entry.path()) {
            *out.entry(format!("{name} gpu {device}")).or_insert(0.0) += ms;
        }
    }
    out
}

/// What the kernel counts per graphics client of a process (`/proc/<pid>/fdinfo`), in milliseconds by device.
fn gpu_times(process: &std::path::Path) -> Vec<(String, f64)> {
    let mut clients = BTreeMap::new();
    for file in std::fs::read_dir(process.join("fdinfo")).into_iter().flatten().flatten() {
        let Ok(text) = std::fs::read_to_string(file.path()) else { continue };
        let field = |name: &str| text.lines().find_map(|l| l.strip_prefix(name)).map(str::trim);
        let (Some(device), Some(client)) = (field("drm-pdev:"), field("drm-client-id:")) else { continue };
        let ns: f64 = text
            .lines()
            .filter(|l| l.starts_with("drm-engine-") && !l.starts_with("drm-engine-capacity"))
            .filter_map(|l| l.split_whitespace().nth(1)?.parse::<f64>().ok())
            .sum();
        clients.insert((device.to_string(), client.to_string()), ns / 1e6);
    }
    clients.into_iter().map(|((device, _), ms)| (device, ms)).collect()
}
