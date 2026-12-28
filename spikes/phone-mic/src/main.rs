use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, SystemTime};
use std::{env, fs};

use phone_mic::backend::PhoneBackend;
use phone_mic::certificate::server_config;
use phone_mic::lab::{Browser, RATE, Taped, Tapes, Verdict, begins_at, judge, memory_mb, moves, song, threads_cpu, write_wav};
use phone_mic::server::{Heard, Served, Tls, router};
use phone_mic::sim::{self, Case, drift, quantile};
use phone_mic::wifi::{PASSED, Wifi, stand_between};
use serde_json::json;
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio::time::{Instant, sleep};
use uk_audio::mics::{MicEngine, MicEvent, MicSlot};
use uk_audio::{AudioBackend, clock};
use uk_core::players::{MicBinding, MicChannelSide};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const HELP: &str = "\
phone-mic sim                        placing, in computed time, against the truth
phone-mic serve [--port 4848] [--address 127.0.0.1] [--delay 150] [--refuse-socket true]
phone-mic lab [--phones 4] [--seconds 300] [--wifi none|ordinary|bad] [--way socket|post|auto] [--pause <sec>,<sec>]
              [--lose 0.01] [--delay 150] [--mic auto|worklet] [--stall no|yes|ignored]
                                     real browsers with a file as their microphone";

fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    let what = args.next().unwrap_or_default();
    let mut options = BTreeMap::new();
    while let Some(name) = args.next() {
        let value = args.next().ok_or_else(|| format!("{name}: a value is missing"))?;
        options.insert(name.trim_start_matches('-').to_owned(), value);
    }
    let option = |name: &str, usual: &str| options.get(name).cloned().unwrap_or_else(|| usual.to_owned());
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).thread_name("net").enable_all().build()?;
    match what.as_str() {
        "sim" => {
            simulate();
            Ok(())
        }
        "serve" => {
            let address = SocketAddr::new(option("address", "127.0.0.1").parse()?, option("port", "4848").parse()?);
            runtime.block_on(serve(address, option("delay", "150").parse()?, option("refuse-socket", "false").parse()?))
        }
        "lab" => {
            let mut pauses = vec![];
            if let Some((at, length)) = option("pause", "").split_once(',') {
                pauses.push((at.parse::<f64>()? * 1e3, length.parse::<f64>()? * 1e3));
            }
            runtime.block_on(measure(Lab {
                phones: option("phones", "4").parse()?,
                seconds: option("seconds", "300").parse()?,
                wifi: match option("wifi", "ordinary").as_str() {
                    "none" => Wifi::None,
                    "ordinary" => Wifi::Ordinary,
                    "bad" => Wifi::Bad,
                    other => return Err(format!("no such Wi-Fi: {other}").into()),
                },
                way: option("way", "auto"),
                pauses,
                lose: option("lose", "0").parse()?,
                delay_ms: option("delay", "150").parse()?,
                mic: option("mic", "auto"),
                stall: option("stall", "no"),
            }))
        }
        _ => {
            println!("{HELP}");
            Ok(())
        }
    }
}

/// `spikes/phone-mic/local`, which git ignores.
fn local() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("local")
}

fn simulate() {
    let usual = |seed| Case {
        wifi: Wifi::Ordinary,
        seconds: 300.0,
        converter_ppm: 0.0,
        clock_ppm: 0.0,
        delay_ms: 150.0,
        lose: 0.0,
        pauses: vec![],
        interruption: None,
        seed,
    };
    println!(
        "20 songs of 5 minutes each. Off: from where it was sung, ms. Drift: last 30 s against the first 30 s, ms (worst song)."
    );
    println!("{:<46}{:>8}{:>8}{:>8}{:>8}{:>10}{:>7}", "", "off 50%", "99 %", "worst", "drift", "silent %", "jumps");
    type Change = fn(&mut Case);
    let cases: [(&str, Change); 10] = [
        ("no Wi-Fi trouble", |c| c.wifi = Wifi::None),
        ("ordinary Wi-Fi", |_| {}),
        ("ordinary, converter +200 ppm", |c| c.converter_ppm = 200.0),
        ("ordinary, converter -200, phone clock +50 ppm", |c| (c.converter_ppm, c.clock_ppm) = (-200.0, 50.0)),
        ("ordinary, 2 % of the blocks lost", |c| c.lose = 0.02),
        ("ordinary, a pause of 2 s", |c| c.pauses = vec![(100_000.0, 2_000.0)]),
        ("ordinary, the phone stands still for 5 s", |c| c.interruption = Some((100_000.0, 5_000.0))),
        ("ordinary, the browser puts in 10 ms", |c| c.interruption = Some((100_000.0, -10.0))),
        ("bad Wi-Fi", |c| c.wifi = Wifi::Bad),
        ("bad Wi-Fi, 300 ms to wait", |c| (c.wifi, c.delay_ms) = (Wifi::Bad, 300.0)),
    ];
    for (name, change) in cases {
        let (mut off, mut worst_drift, mut silent, mut jumps) = (vec![], 0f64, 0.0, 0);
        for seed in 1..=20 {
            let mut case = usual(seed);
            change(&mut case);
            let outcome = sim::run(&case);
            let drift = drift(&outcome.errors);
            if drift.abs() > worst_drift.abs() {
                worst_drift = drift;
            }
            off.extend(outcome.errors.iter().map(|e| e.abs()));
            silent += outcome.silent_share * 5.0;
            jumps += outcome.stats.jumps;
        }
        let [half, most, worst] = [0.5, 0.99, 1.0].map(|share| quantile(&off, share));
        println!("{name:<46}{half:>8.2}{most:>8.2}{worst:>8.2}{worst_drift:>8.2}{silent:>10.2}{jumps:>7}");
    }
    println!("\nWhat a block needs from its last sample to the computer, ms, and how many come too late for a wait of …");
    println!(
        "{:<12}{:>7}{:>7}{:>7}{:>8}{:>9}{:>9}{:>9}{:>9}{:>9}",
        "", "50 %", "99 %", "99.9 %", "worst", "60 ms", "100", "150", "200", "300"
    );
    for (name, wifi) in [("ordinary", Wifi::Ordinary), ("bad", Wifi::Bad)] {
        let needed: Vec<f64> = (1..=20).flat_map(|seed| sim::run(&Case { wifi, ..usual(seed) }).needed_ms).collect();
        let [half, most, nearly, worst] = [0.5, 0.99, 0.999, 1.0].map(|share| quantile(&needed, share));
        let late = [60.0, 100.0, 150.0, 200.0, 300.0]
            // The first sample of a block is 20 ms older than the last, and heard first.
            .map(|wait| 100.0 * needed.iter().filter(|n| **n > wait - 20.0).count() as f64 / needed.len() as f64)
            .map(|share| format!("{share:>7.2} %"));
        println!("{name:<12}{half:>7.1}{most:>7.1}{nearly:>7.1}{worst:>8.1}{}", late.concat());
    }
}

/// The page, for a browser on this computer. What the phones do is printed.
async fn serve(address: SocketAddr, delay_ms: f64, refuse_socket: bool) -> Result<()> {
    let config = server_config(&local().join("certificate"), address.ip())?;
    let backend = PhoneBackend::start(delay_ms);
    let (began, mut phones) = mpsc::unbounded_channel();
    let heard = Heard::default();
    let served = Served { backend: backend.clone(), heard: heard.clone(), lose: 0.0, refuse_socket, began };
    let listener = TcpListener::bind(address).await?;
    println!("https://{address}/   (Ctrl+C ends it)");
    let tls = Tls::new(listener, config)?;
    tokio::spawn(async move { axum::serve(tls, router(served)).await });
    let mut engines = BTreeMap::new();
    while let Some(phone) = phones.recv().await {
        println!("{phone} is here");
        if !engines.contains_key(&phone) {
            engines.insert(phone.clone(), engine(backend.clone(), &[phone], heard.clone()));
        }
    }
    Ok(())
}

/// The app's own engine on these phones. Tells the page what it hears.
fn engine(backend: Arc<dyn AudioBackend>, phones: &[String], heard: Heard) -> MicEngine {
    let slots: Vec<MicSlot> = (0..)
        .zip(phones)
        .map(|(player_id, phone)| MicSlot {
            player_id,
            mic: MicBinding::new(phone.clone(), MicChannelSide::Left),
            input_gain: 1.0,
            threshold: 0.003,
        })
        .collect();
    let names = phones.to_vec();
    MicEngine::start(backend, &slots, move |event| match event {
        MicEvent::Analyzed(samples) => {
            let mut heard = heard.lock().unwrap();
            for sample in samples {
                let says = json!({ "midi": sample.midi_note, "level": sample.level_rms });
                heard.insert(names[sample.player_id as usize].clone(), says);
            }
        }
        MicEvent::DeviceLost(id) => println!("{id} is gone"),
        MicEvent::DeviceBack(id) => println!("{id} is back"),
    })
}

struct Lab {
    phones: usize,
    seconds: usize,
    wifi: Wifi,
    way: String,
    /// From the start of the server, ms.
    pauses: Vec<(f64, f64)>,
    lose: f64,
    delay_ms: f64,
    /// How the page reads its microphone: `worklet`, or `auto`: directly where the browser can.
    mic: String,
    /// `yes`: the browser's sound stands still for 40 ms every 15 s; `ignored`: and the page does nothing about it.
    stall: String,
}

fn chromium() -> Result<String> {
    if let Ok(path) = env::var("CHROMIUM") {
        return Ok(path);
    }
    let cache = PathBuf::from(env::var("HOME")?).join(".cache/ms-playwright");
    let mut found: Vec<_> =
        fs::read_dir(cache)?.flatten().map(|e| e.path().join("chrome-linux/headless_shell")).filter(|p| p.exists()).collect();
    found.sort();
    Ok(found.pop().ok_or("no Chromium: give its path in CHROMIUM")?.display().to_string())
}

async fn measure(lab: Lab) -> Result<()> {
    let folder = local().join(format!("lab-{}", std::process::id()));
    fs::create_dir_all(&folder)?;
    let result = measure_in(&folder, lab).await;
    fs::remove_dir_all(&folder)?;
    result
}

async fn measure_in(folder: &Path, lab: Lab) -> Result<()> {
    let home: IpAddr = Ipv4Addr::LOCALHOST.into();
    let config = server_config(&local().join("certificate"), home)?;
    let listener = TcpListener::bind((home, 0)).await?;
    let between = TcpListener::bind((home, 0)).await?;
    let (server, door) = (listener.local_addr()?, between.local_addr()?);

    let memory_before = memory_mb();
    let phones = PhoneBackend::start(lab.delay_ms);
    let (began, mut arrived) = mpsc::unbounded_channel();
    let heard = Heard::default();
    let served = Served { backend: phones.clone(), heard: heard.clone(), lose: lab.lose, refuse_socket: false, began };
    let tls = Tls::new(listener, config)?;
    tokio::spawn(async move { axum::serve(tls, router(served)).await });
    // The invented Wi-Fi has a thread of its own, which does not count as the app's.
    let (wifi, pauses, between, started) = (lab.wifi, lab.pauses.clone(), between.into_std()?, Instant::now());
    std::thread::Builder::new().name("wifi".into()).spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("a runtime");
        runtime.block_on(async {
            let between = TcpListener::from_std(between).expect("a listener");
            stand_between(between, server, wifi, pauses, started).await;
        });
    })?;

    let chromium = chromium()?;
    let names: Vec<String> = (1..=lab.phones).map(|n| format!("phone{n}")).collect();
    let (mut songs, mut browsers) = (vec![], vec![]);
    for (n, name) in (1u64..).zip(&names) {
        let song = song(lab.seconds, n);
        let wav = folder.join(format!("{name}.wav"));
        write_wav(&wav, &song)?;
        songs.push(song);
        let address = format!("https://{door}/?auto=1&phone={name}&way={}&mic={}&stall={}", lab.way, lab.mic, lab.stall);
        browsers.push(Browser::open(&chromium, &folder.join(name), &wav, &address)?);
    }
    let mut here = BTreeSet::new();
    while here.len() < lab.phones {
        let name = tokio::time::timeout(Duration::from_secs(40), arrived.recv()).await.map_err(|_| "a browser did not come")?;
        if let Some(phone) = name.as_ref().and_then(|name| phones.known(name)) {
            phone.placer().raw = Some(Vec::with_capacity((lab.seconds + 30) * RATE));
        }
        here.extend(name);
    }
    let tapes = Tapes::default();
    let taped = Arc::new(Taped { phones: phones.clone(), tapes: tapes.clone(), seconds: lab.seconds + 20 });
    // The songs and the tapes are the lab's, not the app's; an empty tape takes no memory yet.
    let songs_mb = songs.iter().map(|s| s.len() * 4).sum::<usize>() as f64 / 1048576.0;
    let engine = engine(taped, &names, heard);
    // What the wall clock is ahead of the core's.
    let wall_ms = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH)?.as_secs_f64() * 1e3 - clock::now_us() / 1e3;
    sleep(Duration::from_secs(5)).await;
    let memory = memory_mb() - memory_before - songs_mb;
    let passed = || [0, 1].map(|n: usize| PASSED[n].load(Relaxed));
    let (before, bytes, since) = (threads_cpu(), passed(), Instant::now());
    sleep(Duration::from_secs(lab.seconds as u64)).await;
    let (after, seconds) = (threads_cpu(), since.elapsed().as_secs_f64());
    let bytes = [0, 1].map(|n| (passed()[n] - bytes[n]) as f64 * 8.0 / seconds / 1e6);
    let (pace, lines) = (engine.pace(), engine.stats());
    drop(engine);
    drop(browsers);

    let Lab { phones: count, seconds: length, wifi, way, pauses, lose, delay_ms, mic, stall } = lab;
    println!(
        "{count} phones, {length} s, Wi-Fi {wifi:?}, way {way}, pauses {pauses:?}, lost {lose}, wait {delay_ms} ms, microphone {mic}, stalls {stall}"
    );
    println!("engine: {pace:?}");
    let tapes = tapes.lock().unwrap();
    // Every phone's tape is judged on a thread of its own.
    let judged: Vec<Option<Verdict>> = std::thread::scope(|scope| {
        let tapes = &*tapes;
        let judge_one = move |name: &String, song: &Vec<f32>| {
            let tape = tapes.iter().find(|(id, _)| id == name).map(|(_, tape)| tape.lock().unwrap())?;
            judge(song, &tape.samples)
        };
        let threads: Vec<_> = names.iter().zip(&songs).map(|(name, song)| scope.spawn(move || judge_one(name, song))).collect();
        threads.into_iter().map(|thread| thread.join().ok().flatten()).collect()
    });
    for ((name, song), verdict) in names.iter().zip(&songs).zip(&judged) {
        let phone = phones.known(name).ok_or("a phone is not known")?;
        let says = phone.says.lock().unwrap().clone();
        println!("\n{name}: {:?}", phone.stats());
        if let Some(raw) = phone.placer().raw.take() {
            let raw_moves = begins_at(song, &raw).map(|at| moves(song, &raw, at));
            println!("  in the browser the sound moved at (s of the song, ms): {raw_moves:.2?}");
        }
        println!("  sent by the page: {}; what happened there: {}", says["count"], says["happened"]);
        println!("  {}", says["works"]["raw"]["text"]);
        // Browser and server share this computer's clock, so the step between them is known without any Wi-Fi.
        if let (Some(step), Some(origin)) = (phone.placer().clock_step_ms(), says["senderOrigin"].as_f64()) {
            println!("  its clock found with an error of {:.2} ms", step - (origin - wall_ms));
        }
        if let Some((_, line)) = lines.iter().find(|(id, _)| id == name) {
            println!("  handed on: {} blocks, longest {:.2} ms", line.callbacks, line.longest_ms);
        }
        if let Some((_, tape)) = tapes.iter().find(|(id, _)| id == name) {
            println!("  block times uneven by at most {:.3} ms", tape.lock().unwrap().uneven_us / 1e3);
        }
        match verdict {
            Some(verdict) => tell(verdict),
            None => println!("  NOT the song"),
        }
    }
    println!("\nCPU, % of one core:");
    let mut own = 0.0;
    for (thread, spent) in &after {
        let share = (spent - before.get(thread).copied().unwrap_or(0.0)) / seconds * 100.0;
        println!("  {thread:<16}{share:>6.2}");
        if thread == "net" || thread == "phones" {
            own += share;
        }
    }
    println!("  net + phones: {own:.2}");
    println!(
        "Memory for the phones and the server: about {memory:.0} MB. Network: {:.2} Mbit/s from the phones, {:.2} to them",
        bytes[0], bytes[1]
    );
    Ok(())
}

fn tell(verdict: &Verdict) {
    let middle = quantile(&verdict.places, 0.5);
    let off: Vec<f64> = verdict.places.iter().map(|p| (p - middle).abs()).collect();
    // Every stretch that is more than 5 ms off: from, to (seconds of the song), at most (ms).
    let mut stretches: Vec<(f64, f64, f64)> = vec![];
    for (second, off) in verdict.seconds.iter().zip(&off).filter(|(_, off)| **off > 5.0) {
        match stretches.last_mut().filter(|(_, to, _)| second - *to < 0.5) {
            Some((_, to, most)) => (*to, *most) = (*second, most.max(*off)),
            None => stretches.push((*second, *second, *off)),
        }
    }
    println!("  more than 5 ms off (from s, to s, at most ms): {stretches:.1?}");
    let [half, most, worst] = [0.5, 0.99, 1.0].map(|share| quantile(&off, share));
    let within = 100.0 * off.iter().filter(|o| **o <= 20.0).count() as f64 / off.len().max(1) as f64;
    println!(
        "  placed: {} pieces of 20 ms, off 50 % {half:.2} ms, 99 % {most:.2} ms, worst {worst:.2} ms, within 20 ms {within:.2} %",
        off.len()
    );
    println!(
        "  drift over the song {:.2} ms; silent {:.3} %, not recognised {:.3} %",
        drift(&verdict.places),
        verdict.silent_share * 100.0,
        verdict.unknown_share * 100.0
    );
    let pitch = &verdict.pitch;
    let cents: Vec<f64> = pitch.cents.iter().map(|c| c.abs()).collect();
    println!(
        "  pitch: {} of {} readings with a note are the same ({:.2} %); cents apart 50 % {:.2}, 99 % {:.2}",
        pitch.same,
        pitch.sung,
        100.0 * f64::from(pitch.same) / f64::from(pitch.sung.max(1)),
        quantile(&cents, 0.5),
        quantile(&cents, 0.99)
    );
}
