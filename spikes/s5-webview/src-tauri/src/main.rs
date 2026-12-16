//! Spike S5: does Solid 2 in this system's web view carry the interface?
//!
//! The page runs one scenario, reports numbers through typed commands and the app closes itself. See ../RESULT.md.

mod bridge;
mod native;

use std::{
    path::PathBuf,
    sync::Mutex,
    time::{Duration, Instant},
};

use serde::Serialize;
use tauri::{Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_specta::{Builder, collect_commands, collect_events};

/// What the page should do, from the command line.
#[derive(Clone, Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RunConfig {
    /// `menu`, `table`, `canvas`, `keys` or `bridge`.
    pub scenario: String,
    /// Length of one measured pass, in seconds.
    pub seconds: f64,
    /// A free word that picks a variant of the scenario.
    pub variant: String,
    /// False when a person is trying the pages by hand: nothing starts or closes by itself.
    pub auto: bool,
}

struct App {
    config: RunConfig,
    out_dir: PathBuf,
}

/// Microseconds since the core started, the core's own clock.
pub fn core_now_us() -> f64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1e6
}

#[tauri::command]
fn run_config(app: State<'_, App>) -> RunConfig {
    app.config.clone()
}

/// Writes one result document (`<name>.json`) to the output folder.
#[tauri::command]
fn report(app: State<'_, App>, name: String, json: String) -> Result<(), String> {
    let safe: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    let path = app.out_dir.join(format!("{safe}.json"));
    println!("[report] {}", path.display());
    std::fs::write(path, json).map_err(|e| e.to_string())
}

#[tauri::command]
fn log_line(text: String) {
    println!("[page] {text}");
}

#[tauri::command]
fn finish(app: tauri::AppHandle) {
    app.exit(0);
}

fn specta_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new()
        .commands(collect_commands![
            run_config,
            report,
            log_line,
            finish,
            native::environment,
            native::draw_stats,
            native::native_keys,
            native::cpu_times,
            native::snapshot,
            bridge::ping,
            bridge::stream_channel,
            bridge::stream_raw,
            bridge::stream_events,
            bridge::flood_channel,
        ])
        .events(collect_events![bridge::ClockEvent])
        // Floats are exported as `number | null`, because JSON turns NaN and infinity into null. The core never
        // sends those, so `number` it is. This changes the types only, not what is sent.
        .semantic_types(specta_typescript::semantic::Configuration::empty().enable_lossless_floats())
}

fn arg(name: &str) -> Option<String> {
    let mut args = std::env::args().skip_while(|a| a != name);
    args.next()?;
    args.next()
}

fn main() {
    core_now_us();
    let specta = specta_builder();

    if std::env::args().any(|a| a == "--export-bindings") {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/bindings.ts");
        specta
            // rc.30 names the payload of a `Channel<Response>` but does not declare it.
            .export(specta_typescript::Typescript::default().with_raw("type TAURI_RESPONSE = ArrayBuffer;"), path)
            .expect("bindings export");
        println!("wrote {path}");
        return;
    }

    let config = RunConfig {
        scenario: arg("--scenario").unwrap_or_else(|| "menu".into()),
        seconds: arg("--seconds").and_then(|s| s.parse().ok()).unwrap_or(10.0),
        variant: arg("--variant").unwrap_or_default(),
        auto: arg("--scenario").is_some() && !std::env::args().any(|a| a == "--manual"),
    };
    let out_dir = PathBuf::from(arg("--out").unwrap_or_else(|| "local/results".into()));
    std::fs::create_dir_all(&out_dir).expect("output folder");

    // Whatever happens in the page, an automatic run ends by itself.
    let limit_sec: u64 = arg("--limit").and_then(|s| s.parse().ok()).unwrap_or(240);
    if config.auto {
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(limit_sec));
            eprintln!("[watchdog] {limit_sec} s are over, closing");
            std::process::exit(3);
        });
    }

    let (scenario, auto) = (config.scenario.clone(), config.auto);
    tauri::Builder::default()
        .invoke_handler(specta.invoke_handler())
        .manage(App { config, out_dir })
        .manage(Mutex::new(native::Recorder::default()))
        .setup(move |app| {
            specta.mount_events(app)?;
            let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title(format!("S5 {scenario}"))
                .inner_size(1920.0, 1080.0)
                .decorations(false)
                .transparent(true)
                // An automatic run does not take the keyboard from whoever works here, unless keys are the test.
                .focused(!auto || scenario == "keys")
                .build()?;
            native::watch(&window);
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Destroyed = event {
                window.app_handle().exit(0);
            }
        })
        .run(tauri::generate_context!())
        .expect("tauri application");
}
