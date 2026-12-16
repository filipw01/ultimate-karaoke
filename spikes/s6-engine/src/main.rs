//! Plays the app around the supervisor. Every command is one start of "the app".
//!
//!   s6-engine ensure              start the engine, or attach to the running one, and leave it running
//!   s6-engine run <audio> <lang>  ensure, queue the song, slow the engine down while "singing", show the chart, stop
//!   s6-engine interrupt <audio> <lang>  stop in the middle of a separation, start again: the song goes on
//!   s6-engine background|normal   change its priority
//!   s6-engine status | stop

use std::{
    path::{Path, PathBuf},
    thread::sleep,
    time::{Duration, Instant},
};

use s6_engine::{Config, Engine, ensure, log_path, running};
use serde_json::Value;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn config() -> Config {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().expect("repository");
    let data_dir = std::env::var_os("S6_DATA").map_or(repository.join("spikes/s6-engine/local/data"), PathBuf::from);
    Config {
        command: vec![repository.join(".venv/bin/python").display().to_string(), "main.py".into()],
        working_dir: repository.join("creator/backend"),
        data_dir,
        port: 8016,
        app_version: std::env::var("S6_VERSION").unwrap_or_else(|_| "0.1.0-s6".into()),
        start_timeout: Duration::from_secs(120),
        memory_max: std::env::var("S6_MEMORY").ok(),
    }
}

fn ensure_and_tell(config: &Config) -> Result<Engine> {
    let t = Instant::now();
    let engine = ensure(config).map_err(|e| e.to_string())?;
    println!(
        "{} process {} on port {} in {:.2} s, version {}, {}",
        if engine.attached { "ATTACHED to" } else { "STARTED" },
        engine.record.pid,
        engine.record.port,
        t.elapsed().as_secs_f64(),
        engine.health().ok_or("no health")?.version,
        engine.record.scope.as_deref().unwrap_or("no scope"),
    );
    Ok(engine)
}

fn get(engine: &Engine, path: &str) -> Result<Value> {
    Ok(ureq::get(engine.url(path)).call()?.body_mut().read_json()?)
}

fn upload(engine: &Engine, audio: &Path, language: &str) -> Result<Value> {
    let name = audio.file_name().ok_or("file name")?.to_string_lossy();
    let boundary = "s6-engine-boundary-7f3a";
    let mut body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"queue_language\"\r\n\r\n{language}\r\n\
         --{boundary}\r\nContent-Disposition: form-data; name=\"audio\"; filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
    )
    .into_bytes();
    body.extend(std::fs::read(audio)?);
    body.extend(format!("\r\n--{boundary}--\r\n").into_bytes());
    Ok(ureq::post(engine.url("/api/upload"))
        .header("Content-Type", format!("multipart/form-data; boundary={boundary}"))
        .send(&body[..])?
        .body_mut()
        .read_json()?)
}

fn run(config: &Config, audio: &Path, language: &str) -> Result<()> {
    let mut engine = ensure_and_tell(config)?;
    let id = upload(&engine, audio, language)?["session_id"].as_str().ok_or("session id")?.to_string();
    println!("queued as {id}");
    let start = Instant::now();
    let (mut last, mut slowest) = (String::new(), Duration::ZERO);
    let mut background = false;
    loop {
        // How long a healthy engine may take to answer while its models run
        let t = Instant::now();
        let healthy = engine.health().is_some();
        slowest = slowest.max(t.elapsed());
        if !healthy {
            println!("{:6.1} s  no answer to /api/health within 5 s", start.elapsed().as_secs_f64());
        }
        let queue = get(&engine, "/api/processing-queue")?;
        let item = queue["items"].as_array().and_then(|i| i.iter().find(|s| s["id"] == id.as_str())).ok_or("not in the queue")?;
        let state = item["state"].as_str().unwrap_or("?").to_string();
        if state != last {
            println!("{:6.1} s  {state} {}", start.elapsed().as_secs_f64(), item["error"].as_str().unwrap_or(""));
            last = state.clone();
        }
        // "A song is sung" for ten seconds during the separation
        let singing = state == "separating" && (2.0..12.0).contains(&start.elapsed().as_secs_f64());
        if singing != background {
            background = singing;
            println!("{:6.1} s  background {background}: {}", start.elapsed().as_secs_f64(), engine.set_background(background)?);
        }
        if state == "ready" || state == "failed" {
            break;
        }
        sleep(Duration::from_millis(250));
    }
    println!("memory now and at most, MB: {:?}", engine.memory_mb());
    println!("slowest answer to /api/health: {:.0} ms", slowest.as_secs_f64() * 1e3);
    if last == "ready" {
        let chart = ureq::get(engine.url(&format!("/api/download/{id}/txt"))).call()?.body_mut().read_to_string()?;
        std::fs::write(config.data_dir.join("chart.txt"), &chart)?;
        println!("chart: {} lines, {} notes\n{}", chart.lines().count(), chart.lines().filter(|l| l.starts_with([':', '*', 'F', 'R', 'G'])).count(), chart.lines().take(16).collect::<Vec<_>>().join("\n"));
    }
    let t = Instant::now();
    let gently = engine.stop(Duration::from_secs(10))?;
    println!("stopped in {:.2} s, {}", t.elapsed().as_secs_f64(), if gently { "by itself" } else { "by force" });
    Ok(())
}

fn interrupt(config: &Config, audio: &Path, language: &str) -> Result<()> {
    let mut engine = ensure_and_tell(config)?;
    let id = upload(&engine, audio, language)?["session_id"].as_str().ok_or("session id")?.to_string();
    let state = |engine: &Engine| -> Result<String> {
        let queue = get(engine, "/api/processing-queue")?;
        Ok(queue["items"].as_array().and_then(|i| i.iter().find(|s| s["id"] == id.as_str())).map_or("gone".into(), |s| s["state"].to_string()))
    };
    sleep(Duration::from_secs(8));
    println!("{id} after 8 s: {}", state(&engine)?);
    let t = Instant::now();
    let gently = engine.stop(Duration::from_secs(3))?;
    println!("stopped in {:.2} s, {}", t.elapsed().as_secs_f64(), if gently { "by itself" } else { "by force" });
    let mut engine = ensure_and_tell(config)?;
    sleep(Duration::from_secs(2));
    println!("{id} after the new start: {}", state(&engine)?);
    engine.stop(Duration::from_secs(3))?;
    Ok(())
}

fn main() -> Result<()> {
    let config = config();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let current = || running(&config.data_dir).ok_or("no engine is running");
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["ensure"] => drop(ensure_and_tell(&config)?),
        ["run", audio, language] => run(&config, Path::new(audio), language)?,
        ["interrupt", audio, language] => interrupt(&config, Path::new(audio), language)?,
        ["background"] => println!("background: {}", current()?.set_background(true)?),
        ["normal"] => println!("normal: {}", current()?.set_background(false)?),
        ["status"] => println!("{:?} {:?}", current()?.record, current()?.health()),
        ["stop"] => {
            let t = Instant::now();
            let gently = current()?.stop(Duration::from_secs(10))?;
            println!("stopped in {:.2} s, {}", t.elapsed().as_secs_f64(), if gently { "by itself" } else { "by force" });
        }
        _ => println!("ensure | run <audio> <language> | interrupt <audio> <language> | background | normal | status | stop; log: {}", log_path(&config.data_dir).display()),
    }
    Ok(())
}
