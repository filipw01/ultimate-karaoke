//! Spike S1: libmpv's video under a transparent Tauri web view, in several windows from one decode.
//! See RESULT.md for the question, the options and the numbers.
mod frames;
mod layer_subsurface;
mod layer_widget;
mod mpv;
mod stats;
mod ytstream;

use frames::{Frame, FrameBus};
use gtk::prelude::*;
use serde_json::{json, Value};
use stats::WindowStats;
use std::collections::HashMap;
use std::sync::{atomic::Ordering::*, Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

struct Args(Vec<String>);
impl Args {
    fn get(&self, k: &str) -> Option<&str> {
        self.0.iter().position(|a| a == &format!("--{k}")).and_then(|i| self.0.get(i + 1)).map(|s| s.as_str())
    }
    fn has(&self, k: &str) -> bool {
        self.0.iter().any(|a| a == &format!("--{k}"))
    }
    fn num(&self, k: &str, d: f64) -> f64 {
        self.get(k).map_or(d, |v| v.parse().expect("number"))
    }
}

enum Layer {
    None,
    Subsurface(Arc<layer_subsurface::Slot>),
    Widget(layer_widget::Rect),
}

struct App {
    kind: String,
    bus: Arc<FrameBus>,
    stats: HashMap<String, Arc<WindowStats>>,
    attached: Mutex<Vec<String>>,
    reports: Mutex<HashMap<String, Value>>,
    waiting: Arc<Mutex<Vec<(u64, tauri::UriSchemeResponder)>>>,
}

/// The window system GTK really uses (`GdkWaylandDisplay` or `GdkX11Display`).
static SESSION: std::sync::OnceLock<String> = std::sync::OnceLock::new();

thread_local!(static LAYERS: std::cell::RefCell<HashMap<String, (Layer, gtk::Widget)>> = Default::default());

/// The page says where its hole is (CSS pixels in the web view). The first call creates the layer.
#[tauri::command]
fn rect(window: tauri::WebviewWindow, app: tauri::State<'_, Arc<App>>, label: String, rect: [i32; 4]) {
    let app = app.inner().clone();
    let win = window.clone();
    let _ = window.with_webview(move |wv| {
        // Main thread.
        let view: gtk::Widget = wv.inner().upcast();
        let top = win.gtk_window().unwrap();
        LAYERS.with_borrow_mut(|layers| {
            let (layer, view) = layers.entry(label.clone()).or_insert_with(|| {
                let st = app.stats[&label].clone();
                let layer = match app.kind.as_str() {
                    "subsurface" => Layer::Subsurface(layer_subsurface::Slot::new(&top, &view, &app.bus, st)),
                    "gl" => Layer::Widget(layer_widget::gl(&view, app.bus.clone(), st)),
                    "cairo" => Layer::Widget(layer_widget::cairo(&view, app.bus.clone(), st)),
                    _ => Layer::None,
                };
                let st = app.stats[&label].clone();
                view.connect_draw(move |_, _| {
                    st.painted(frames::now_ns());
                    gtk::glib::Propagation::Proceed
                });
                app.attached.lock().unwrap().push(label.clone());
                (layer, view.clone())
            });
            let [x, y, w, h] = rect;
            match layer {
                Layer::Subsurface(l) => {
                    // The surface also holds GTK's title bar and shadow: ask GTK where the web view is in it.
                    let (ox, oy) = view.translate_coordinates(&top, 0, 0).unwrap_or((0, 0));
                    l.set_rect((ox + x, oy + y, w, h));
                    top.queue_draw();
                }
                Layer::Widget(r) => {
                    r.set((x, y, w, h));
                    top.queue_draw();
                }
                Layer::None => {}
            }
        });
    });
}

#[tauri::command]
fn page_report(app: tauri::State<'_, Arc<App>>, label: String, report: Value) {
    app.reports.lock().unwrap().insert(label, report);
}

fn frame_body(f: &Frame) -> Vec<u8> {
    let mut v = Vec::with_capacity(16 + f.bytes().len());
    for n in [f.seq as usize, f.w, f.h, f.stride] {
        v.extend_from_slice(&(n as u32).to_le_bytes());
    }
    v.extend_from_slice(f.bytes());
    v
}

fn respond(r: tauri::UriSchemeResponder, f: &Frame) {
    r.respond(tauri::http::Response::builder().header("Access-Control-Allow-Origin", "*").header("Content-Type", "application/octet-stream").body(frame_body(f)).unwrap());
}

fn main() {
    let args = Arc::new(Args(std::env::args().skip(1).collect()));
    let kind = args.get("layer").unwrap_or("subsurface").to_string();
    let n = args.num("windows", 3.0) as usize;
    let labels: Vec<String> = match args.get("labels") {
        Some(l) => l.split(',').map(str::to_string).collect(),
        None => ["main", "display1", "display2"].iter().take(n).map(|s| s.to_string()).collect(),
    };
    let bus = FrameBus::new();
    let waiting: Arc<Mutex<Vec<(u64, tauri::UriSchemeResponder)>>> = Default::default();
    if kind == "page" {
        let w = waiting.clone();
        bus.subscribe(move |f| {
            for (_, r) in w.lock().unwrap().drain(..) {
                respond(r, f);
            }
        });
    }
    let app = Arc::new(App {
        kind: kind.clone(),
        bus: bus.clone(),
        stats: labels.iter().map(|l| (l.clone(), Default::default())).collect(),
        attached: Default::default(),
        reports: Default::default(),
        waiting,
    });

    let proto = app.clone();
    tauri::Builder::default()
        .manage(app.clone())
        .invoke_handler(tauri::generate_handler![rect, page_report])
        .register_asynchronous_uri_scheme_protocol("frame", move |_, req, responder| {
            let after: u64 = req.uri().query().and_then(|q| q.strip_prefix("after=")).and_then(|v| v.parse().ok()).unwrap_or(0);
            match proto.bus.latest() {
                Some(f) if f.seq > after => respond(responder, &f),
                _ => proto.waiting.lock().unwrap().push((after, responder)),
            }
        })
        .setup(move |tapp| {
            let _ = SESSION.set(gtk::gdk::Display::default().unwrap().type_().name().to_string());
            for (i, l) in labels.iter().enumerate() {
                let url = WebviewUrl::App(format!("view.html?label={l}&layer={kind}&canvas={}", args.get("canvas").unwrap_or("simple")).into());
                let (w, h) = if l == "main" { (args.num("width", 1180.0), args.num("height", 760.0)) } else { (args.num("display-width", 800.0), args.num("display-height", 450.0)) };
                let win = WebviewWindowBuilder::new(tapp, l, url).title(format!("S1 {l}")).transparent(true).inner_size(w, h).focused(false).build()?;
                if l != "main" && args.has("fullscreen-displays") {
                    // Wayland has no window positions: a window gets onto a display by going fullscreen there.
                    let g = win.gtk_window()?;
                    g.fullscreen_on_monitor(&gtk::gdk::Screen::default().unwrap(), i as i32);
                }
            }
            let handle = tapp.handle().clone();
            std::thread::spawn(move || {
                let ok = run(&handle, &app, &args, &labels);
                if let Err(e) = &ok {
                    eprintln!("FAILED: {e}");
                }
                handle.exit(ok.is_err() as i32);
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .unwrap();
}

fn wait(what: &str, sec: f64, f: impl Fn() -> bool) -> Result<(), String> {
    let t = Instant::now();
    while !f() {
        if t.elapsed().as_secs_f64() > sec {
            return Err(format!("{what}: nothing after {sec} s"));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

fn run(handle: &tauri::AppHandle, app: &Arc<App>, args: &Args, labels: &[String]) -> Result<(), String> {
    wait("pages", 15.0, || app.attached.lock().unwrap().len() == labels.len())?;
    let media_dir = args.get("media-dir").unwrap_or("../../local/media").to_string();
    let source = |m: &str, video: bool| match m.strip_prefix("yt:") {
        Some(id) => mpv::Source::youtube(id, &media_dir, video, true, 720),
        None => Ok(mpv::Source::file(m)),
    };
    let volume = args.get("volume").unwrap_or("0");
    let mut extra = vec![("volume", volume), ("loop-file", "inf"), ("hwdec", args.get("hwdec").unwrap_or("auto-safe"))];
    match args.get("audio-device") {
        Some(d) => extra.push(("audio-device", d)),
        None => extra.push(("ao", "null")),
    }
    // Any other mpv option: --mpv name=value,name=value
    extra.extend(args.get("mpv").unwrap_or("").split(',').filter_map(|o| o.split_once('=')));
    let mut player = None;
    if app.kind != "none" {
        let media = args.get("media").map(str::to_string).unwrap_or(format!("{media_dir}/test_720p30.mp4"));
        let p = mpv::Player::new(mpv::Options { name: "game", extra: &extra, log_level: args.get("mpv-log").unwrap_or("warn"), echo_log: true }, Some(app.bus.clone()))?;
        let t = Instant::now();
        p.load(&source(&media, true)?, media.starts_with("yt:"))?;
        eprintln!("loaded in {} ms, {:?}, hwdec {:?}", t.elapsed().as_millis(), p.size(), p.get("hwdec-current"));
        p.play();
        player = Some(p);
    }
    // A second player on its own device at the same time (S2, acceptance items 1 and 2).
    let mut preview = None;
    if let Some(m) = args.get("preview") {
        let p = mpv::Player::new(mpv::Options { name: "preview", extra: &[("volume", volume), ("loop-file", "inf"), ("audio-device", args.get("preview-device").unwrap_or("auto"))], log_level: "warn", echo_log: true }, None)?;
        p.load(&source(m, false)?, m.starts_with("yt:"))?;
        p.play();
        preview = Some(p);
    }

    std::thread::sleep(Duration::from_secs_f64(args.num("warmup", 2.0)));
    for s in app.stats.values() {
        s.reset();
    }
    let _ = handle.emit("s1-start", ());
    let (cpu0, pub0, t0) = (stats::cpu(), app.bus.published.load(Relaxed), Instant::now());
    let drops = |p: &Option<mpv::Player>| p.as_ref().map(|p| (p.get_i64("decoder-frame-drop-count"), p.get_i64("frame-drop-count")));
    let drops0 = drops(&player);
    let secs = args.num("seconds", 10.0);
    let main = handle.get_webview_window(&labels[0]).unwrap();
    let (mut levels, mut last_pos, mut pos_back) = (vec![], 0.0f64, 0);
    let mut gpu: HashMap<String, (f64, f64)> = HashMap::new();
    let mut steps: Vec<(f64, &str)> = vec![];
    if args.has("resize") {
        steps = vec![(0.2, "resize"), (0.5, "maximize"), (0.6, "unmaximize"), (0.87, "hide"), (0.9, "show")];
        if args.has("fullscreen-displays") {
            steps.extend([(0.7, "fullscreen"), (0.8, "leave-fullscreen")]);
            steps.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
    }
    while t0.elapsed().as_secs_f64() < secs {
        let at = t0.elapsed().as_secs_f64() / secs;
        if steps.first().is_some_and(|s| at >= s.0) {
            let s = steps.remove(0).1;
            eprintln!("step: {s}");
            match s {
                "resize" => {
                    let (w, h) = (args.num("width", 1180.0), args.num("height", 760.0));
                    let t = Instant::now();
                    while t.elapsed().as_secs_f64() < secs * 0.25 {
                        let k = 0.85 + 0.15 * (t.elapsed().as_secs_f64() * 4.0).cos();
                        let _ = main.set_size(tauri::LogicalSize::new(w * k, h * k));
                        std::thread::sleep(Duration::from_millis(16));
                    }
                    let _ = main.set_size(tauri::LogicalSize::new(w, h));
                }
                "maximize" => { let _ = main.maximize(); }
                "unmaximize" => { let _ = main.unmaximize(); }
                "hide" => { let _ = main.hide(); }
                "show" => { let _ = main.show(); }
                "fullscreen" => { let _ = main.set_fullscreen(true); }
                _ => { let _ = main.set_fullscreen(false); }
            }
        }
        if let Some(p) = &player {
            let pos = p.position();
            if pos + 0.001 < last_pos { pos_back += 1 }
            last_pos = pos;
            levels.push(json!({ "t": (t0.elapsed().as_secs_f64() * 10.0).round() / 10.0, "game": p.levels(), "preview": preview.as_ref().map(|p| p.levels()) }));
        }
        for e in std::fs::read_dir("/sys/class/drm").into_iter().flatten().flatten() {
            let dev = e.path().join("device");
            if let (Ok(v), Ok(d)) = (std::fs::read_to_string(dev.join("gpu_busy_percent")), dev.canonicalize()) {
                let g = gpu.entry(d.file_name().unwrap().to_string_lossy().into_owned()).or_insert((0.0, 0.0));
                g.0 += v.trim().parse::<f64>().unwrap_or(0.0);
                g.1 += 1.0;
            }
        }
        let _ = handle.emit("s1-stats", format!("{:.0} s · {} frames published", t0.elapsed().as_secs_f64(), app.bus.published.load(Relaxed) - pub0));
        std::thread::sleep(Duration::from_millis(250));
    }
    let dt = t0.elapsed().as_secs_f64();
    let published = app.bus.published.load(Relaxed) - pub0;
    let cpu1 = stats::cpu();
    let cpu: Vec<(String, f64)> = cpu1.iter().map(|(k, v)| (k.clone(), ((v - cpu0.iter().find(|c| &c.0 == k).map_or(0.0, |c| c.1)) / dt * 1000.0).round() / 10.0)).filter(|c| c.1 > 0.0).collect();
    let windows: HashMap<&String, Value> = labels.iter().map(|l| (l, app.stats[l].report(published))).collect();
    let _ = handle.emit("s1-finish", ());
    wait("page reports", 5.0, || app.reports.lock().unwrap().len() == labels.len())?;
    let d1 = drops(&player);
    let report = json!({
        "layer": app.kind, "args": args.0, "seconds": (dt * 100.0).round() / 100.0,
        "session": SESSION.get(),
        "libmpv": mpv::version(), "webkit": tauri::webview_version().unwrap_or_default(),
        "video": player.as_ref().map(|p| json!({ "size": p.size(), "hwdec": p.get("hwdec-current"), "codec": p.get("video-codec"), "ao": p.get("current-ao"),
            "audio_device": p.get("audio-device"), "fps": p.get("container-fps"), "published": published, "published_fps": (published as f64 / dt * 10.0).round() / 10.0,
            "decoder_drops": d1.unwrap().0 - drops0.unwrap().0, "vo_drops": d1.unwrap().1 - drops0.unwrap().1, "publish_gap_ms": stats::pct(app.bus.times.lock().unwrap().windows(2).skip(30).map(|w| (w[1] - w[0]) as f64 / 1e6).collect()), "pool_starved": app.bus.pool.starved.load(Relaxed), "time_pos_went_back": pos_back })),
        "cpu_percent_of_one_core": cpu.iter().cloned().collect::<HashMap<_, _>>(),
        "cpu_total_without_compositor": (cpu.iter().filter(|c| !c.0.starts_with("kwin")).map(|c| c.1).sum::<f64>() * 10.0).round() / 10.0,
        "gpu_busy_percent_mean": gpu.iter().map(|(k, g)| (k.clone(), (g.0 / g.1).round())).collect::<HashMap<_, _>>(),
        "youtube": { "streams_opened": ytstream::OPENED.load(Relaxed), "pieces": ytstream::REQUESTS.load(Relaxed), "refused": ytstream::REFUSED.load(Relaxed) },
        "native": windows, "page": *app.reports.lock().unwrap(),
        "levels": levels.iter().step_by(4).take(12).collect::<Vec<_>>(),
    });
    let out = serde_json::to_string_pretty(&report).unwrap();
    if let Some(f) = args.get("report") {
        std::fs::write(f, &out).map_err(|e| e.to_string())?;
    } else {
        println!("{out}");
    }
    app.bus.clear();
    drop(preview);
    drop(player);
    eprintln!("players closed");
    let _ = handle.run_on_main_thread(|| LAYERS.with_borrow_mut(|l| {
        for (_, (l, _)) in l.drain() {
            if let Layer::Subsurface(l) = l { l.detach() }
        }
    }));
    std::thread::sleep(Duration::from_millis(100));
    Ok(())
}
