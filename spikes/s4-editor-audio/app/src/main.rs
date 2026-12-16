//! S4: does a playhead drawn by the web view stay with the audio? The core plays and says what is heard when; the page
//! draws and reports each frame; this program compares the two afterwards. Closes by itself.
use editor_audio::chart::Chart;
use editor_audio::clock::{Heard, now_us};
use editor_audio::engine::{EditorAudio, device_rate, force_short_cycle};
use editor_audio::mixer::{Command, Plan};
use editor_audio::song::Song;
use s3_mics::portaudio::Backend;
use s3_mics::rt_alloc::{self, RtAlloc};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::ipc::Channel;
use tauri::{State, WebviewUrl, WebviewWindowBuilder};

mod evaluate;

#[global_allocator]
static ALLOC: RtAlloc = RtAlloc;

const USAGE: &str = "s4-playhead <song folder> [--seconds 600] [--device id] [--loudness 0] [--steady]
Loudness 0 (the default) is silent: the mix runs on the real device with the gain at 0.";

type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// One part of the run: from this core time on, under this name, in a loop of this length.
#[derive(Clone)]
pub struct Mark {
    pub at_us: f64,
    pub name: String,
    pub loop_sec: f64,
}

pub struct App {
    audio: Mutex<EditorAudio>,
    heard: Arc<editor_audio::clock::Published>,
    notes: Vec<(f64, f64, i32)>,
    /// performance.now() when drawn, the animation frame's own time, the position drawn.
    pub frames: Mutex<Vec<[f64; 3]>>,
    /// performance.now() before and after, the core's time in between.
    pub pings: Mutex<Vec<[f64; 3]>>,
    /// performance.now() when a message came, its `at_us`, its `sent_us`.
    pub arrivals: Mutex<Vec<[f64; 3]>>,
    pub offset: Mutex<f64>,
    pub marks: Mutex<Vec<Mark>>,
    pub sent: Mutex<u64>,
    /// Is the page cross-origin isolated, and how coarse is its performance.now(), ms?
    pub page_clock: Mutex<(bool, f64)>,
}

#[derive(Clone, Serialize)]
struct Message {
    at_us: f64,
    /// Only for the measurement.
    sent_us: f64,
    position_sec: f64,
    speed: f64,
    loop_start_sec: f64,
    loop_end_sec: f64,
    jump: f64,
    jump_at_us: f64,
}

impl From<Heard> for Message {
    fn from(h: Heard) -> Self {
        Message { at_us: h.at_us, sent_us: now_us(), position_sec: h.position_sec, speed: h.speed, loop_start_sec: h.loop_start_sec, loop_end_sec: h.loop_end_sec, jump: h.jump, jump_at_us: h.jump_at_us }
    }
}

type Core<'a> = State<'a, Arc<App>>;

#[tauri::command(async)]
fn ping() -> f64 {
    now_us()
}

#[tauri::command(async)]
fn notes(app: Core) -> Vec<(f64, f64, i32)> {
    app.notes.clone()
}

#[tauri::command(async)]
fn report(app: Core, frames: Vec<[f64; 3]>) {
    app.frames.lock().unwrap().extend(frames);
}

#[tauri::command(async)]
fn report_pings(app: Core, pings: Vec<[f64; 3]>, arrivals: Vec<[f64; 3]>, offset: f64) {
    app.arrivals.lock().unwrap().extend(arrivals);
    app.pings.lock().unwrap().extend(pings);
    *app.offset.lock().unwrap() = offset;
}

#[tauri::command(async)]
fn page_clock(app: Core, isolated: bool, step_ms: f64) {
    *app.page_clock.lock().unwrap() = (isolated, step_ms);
}

#[tauri::command(async)]
fn failed(message: String) {
    eprintln!("the page failed: {message}");
    std::process::exit(1);
}

/// Twenty messages a second, and one at once when the position jumps or the speed changes.
#[tauri::command(async)]
fn follow(app: Core, channel: Channel<Message>) {
    let app = app.inner().clone();
    std::thread::spawn(move || {
        let (mut sent, mut jump) = (Instant::now() - Duration::from_secs(1), -1.0);
        loop {
            let h = app.heard.get();
            if h.at_us > 0.0 && (h.jump != jump || sent.elapsed() >= Duration::from_millis(50)) {
                if channel.send(h.into()).is_err() {
                    return;
                }
                (sent, jump) = (Instant::now(), h.jump);
                *app.sent.lock().unwrap() += 1;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    });
}

/// What an editor does in a session, in shares of the whole time.
fn script(app: &App, seconds: f64, steady: bool, frames: i64, rate: f64) {
    let start = Instant::now();
    let until = |share: f64| std::thread::sleep(Duration::from_secs_f64(seconds * share).saturating_sub(start.elapsed()));
    let whole = Some((0, frames));
    let part = |name: &str, speed: f64, region: Option<(i64, i64)>, from: Option<f64>| {
        let mut a = app.audio.lock().unwrap();
        let (s, e) = region.unwrap();
        app.marks.lock().unwrap().push(Mark { at_us: now_us(), name: name.into(), loop_sec: (e - s) as f64 / rate });
        a.remote.send(Command::Loop(region));
        a.remote.send(Command::Speed(speed));
        if let Some(sec) = from {
            a.remote.send(Command::Seek((sec * rate) as i64));
        }
    };
    if steady {
        part("speed 1", 1.0, whole, None);
        return until(1.0);
    }
    part("speed 1", 1.0, whole, None);
    until(0.5);
    part("speed 0.5", 0.5, whole, None);
    until(0.6);
    part("speed 0.7, 3.2 s loop", 0.7, Some(((60.0 * rate) as i64, (63.2 * rate) as i64)), Some(60.0));
    until(0.7);
    part("speed 1, a seek every 2 s", 1.0, whole, None);
    let mut n = 0u64;
    while start.elapsed().as_secs_f64() < seconds * 0.8 {
        std::thread::sleep(Duration::from_secs(2).min(Duration::from_secs_f64((seconds * 0.8 - start.elapsed().as_secs_f64()).max(0.0))));
        n += 1;
        app.audio.lock().unwrap().remote.send(Command::Seek((((n * 37) % 200) as f64 * rate) as i64));
    }
    part("speed 0.85", 0.85, whole, None);
    until(0.9);
    part("speed 1 again", 1.0, whole, None);
    until(1.0);
}

fn main() -> Res<()> {
    force_short_cycle();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let option = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(String::as_str);
    let dir = Path::new(args.first().filter(|a| !a.starts_with("--")).ok_or(USAGE)?);
    let seconds: f64 = option("--seconds").unwrap_or("600").parse()?;
    let loudness: f32 = option("--loudness").unwrap_or("0").parse::<f32>()?.clamp(0.0, 1.0);
    let steady = args.iter().any(|a| a == "--steady");

    let backend = Backend::new()?;
    let device = match option("--device") {
        Some(id) => id.to_string(),
        None => backend.devices().into_iter().find(|d| d.is_default_output).ok_or("no default output")?.id,
    };
    let files: Vec<PathBuf> = std::fs::read_dir(dir)?.map(|f| f.map(|f| f.path())).collect::<Result<_, _>>()?;
    let find = |end: &str| files.iter().find(|f| f.to_string_lossy().ends_with(end)).ok_or(format!("no …{end} in the folder"));
    let song = Arc::new(Song::load(&[find("[VOC].mp3")?, find("[INSTR].mp3")?], device_rate(&backend, &device)?)?);
    let chart = Chart::read(find(".txt")?)?;
    let (rate, frames) = (song.rate as f64, song.frames());
    let sec = |beat: f64| chart.sample(beat, song.rate) as f64 / rate;
    let shown_notes = chart.notes.iter().map(|n| (sec(n.start_beat), sec(n.start_beat + n.beats), n.pitch)).collect();
    let plan = Arc::new(Plan::of_chart(&chart, &song, true, true));
    let mut audio = EditorAudio::open(&backend, &device, song, 0.05, (seconds * 200.0) as usize + 4000)?;
    println!("{device}, {rate} Hz, buffer {:.0} ms, {seconds} s, loudness {loudness}", audio.line.latency_sec * 1000.0);
    for c in [Command::Plan(plan), Command::Master(loudness), Command::Loop(Some((0, frames))), Command::Play] {
        audio.remote.send(c);
    }
    let heard = audio.heard.clone();
    let app = Arc::new(App { audio: Mutex::new(audio), heard, notes: shown_notes, frames: Default::default(), pings: Default::default(), arrivals: Default::default(), offset: Default::default(), marks: Default::default(), sent: Default::default(), page_clock: Default::default() });

    tauri::Builder::default()
        .manage(app.clone())
        .invoke_handler(tauri::generate_handler![ping, notes, report, report_pings, page_clock, failed, follow])
        .setup(move |tauri| {
            WebviewWindowBuilder::new(tauri, "main", WebviewUrl::App("index.html".into()))
                .title("S4 playhead (closes by itself)")
                .inner_size(900.0, 240.0)
                .focused(false)
                .build()?;
            let handle = tauri.handle().clone();
            std::thread::spawn(move || {
                script(&app, seconds, steady, frames, rate);
                // The last batch of frames comes within a second.
                std::thread::sleep(Duration::from_millis(1300));
                let audio = app.audio.lock().unwrap();
                evaluate::print(&app, &audio.log.rows(), rate);
                let s = &audio.line.stats;
                println!("stream: {} callbacks of {}–{} frames, longest {:.2} ms, underflows {}, allocations {}, panicked {}", s.callbacks.load(Relaxed), s.min_block.load(Relaxed), s.max_block.load(Relaxed), s.longest_ns.load(Relaxed) as f64 / 1e6, s.output_underflows.load(Relaxed), rt_alloc::violations(), s.panicked.load(Relaxed));
                drop(audio);
                handle.exit(0);
            });
            Ok(())
        })
        .run(tauri::generate_context!())?;
    Ok(())
}
