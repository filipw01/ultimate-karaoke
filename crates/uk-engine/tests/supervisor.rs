#![cfg(unix)]
//! The supervisor against a stand-in engine (tests/fake_engine.py). No models, no real data folder.

use std::{
    fs,
    net::TcpStream,
    path::Path,
    process::{Child, Command},
    sync::{
        OnceLock,
        atomic::{AtomicU16, Ordering},
    },
    time::{Duration, Instant},
};

use tempfile::TempDir;
use uk_engine::{Config, Error, FORBIDDEN_PORT, State, ensure, find, log_path};

/// Far more than anything takes: on a computer that is out of memory, Python alone needs many seconds to start.
const PATIENCE: Duration = Duration::from_secs(30);
const START_TIMEOUT: Duration = Duration::from_secs(60);

const STAND_IN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fake_engine.py");

/// A port of its own for every test, below those the system gives away by itself, and the next three with it: where
/// somebody listens, the engine takes the next one, which must not be another test's. Nobody listens there to find out,
/// see `free_port` in the crate.
fn free_port() -> u16 {
    static NEXT: AtomicU16 = AtomicU16::new(0);
    static BLOCK: OnceLock<(u16, fs::File)> = OnceLock::new();
    // Other runs of these tests, at the same time, have other blocks of 200
    let (first, _lock) = BLOCK.get_or_init(|| {
        let lock = |block: u16| fs::File::create(std::env::temp_dir().join(format!("uk-engine-tests-{block}.lock"))).ok();
        (100..160)
            .filter_map(|block| Some((block * 200, lock(block)?)))
            .find(|(_, file)| file.try_lock().is_ok())
            .expect("ports for these tests")
    });
    loop {
        let port = first + NEXT.fetch_add(4, Ordering::Relaxed);
        if TcpStream::connect(("127.0.0.1", port)).is_err() {
            return port;
        }
    }
}

/// A data folder. When it goes, also because a test failed, every stand-in that was started on it is ended.
struct Folder(TempDir);

impl Drop for Folder {
    fn drop(&mut self) {
        let folder = self.0.path().display().to_string();
        let pids = fs::read_to_string(self.0.path().join("pids")).unwrap_or_default();
        for pid in pids.lines().filter_map(|pid| pid.parse::<u32>().ok()) {
            let command = process_field(pid, "command");
            // Not a stranger that got the number
            if command.contains(&folder) {
                // SAFETY: a plain system call.
                unsafe { libc::kill(pid as i32, libc::SIGKILL) };
            }
        }
    }
}

fn setup(environment: &[(&str, &str)]) -> (Folder, Config) {
    let folder = tempfile::tempdir().unwrap();
    let port = free_port();
    let mut command = vec!["/usr/bin/env".to_string()];
    command.extend(environment.iter().map(|(k, v)| format!("{k}={v}")));
    command.extend(["python3".into(), STAND_IN.into()]);
    let config = Config::new(command, "/".into(), folder.path().into(), "1");
    (Folder(folder), Config { port, start_timeout: START_TIMEOUT, ..config })
}

fn version(engine: &mut uk_engine::Engine) -> String {
    match engine.state() {
        State::Ready(health) => health.version,
        other => panic!("{other:?}"),
    }
}

fn starts(dir: &Path) -> usize {
    fs::read(dir.join("starts")).map_or(0, |b| b.len())
}

fn process_field(pid: u32, field: &str) -> String {
    let output = Command::new("ps").args(["-ww", "-p", &pid.to_string(), "-o", &format!("{field}=")]).output().unwrap();
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

fn alive(pid: u32) -> bool {
    let status = process_field(pid, "stat");
    !status.is_empty() && !status.starts_with('Z')
}

fn comes_true(mut what: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + PATIENCE;
    while Instant::now() < end {
        if what() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

/// A process that was killed is there for a moment longer.
fn ends(pid: u32) -> bool {
    comes_true(|| !alive(pid))
}

#[test]
fn starts_logs_and_stops() {
    let (_folder, config) = setup(&[]);
    let mut engine = ensure(&config).unwrap();
    assert!(!engine.attached);
    assert_eq!(engine.record.port, config.port);
    assert_eq!(version(&mut engine), "1");
    assert!(fs::read_to_string(log_path(&config.data_dir)).unwrap().contains("fake engine → starting"));
    assert!(engine.stop(PATIENCE).unwrap(), "SIGTERM is enough");
    assert!(!alive(engine.record.pid));
    assert!(find(&config).is_none());
}

#[test]
fn a_second_start_attaches_and_may_stop_it() {
    let (_folder, config) = setup(&[]);
    // The first app "crashes": it never stops its engine.
    let mut first = ensure(&config).unwrap();
    let mut second = ensure(&config).unwrap();
    assert!(second.attached);
    assert_eq!(first.record, second.record);
    assert_eq!(starts(&config.data_dir), 1);
    // `first` is our own child, so it is a zombie until somebody waits for it; that counts as ended.
    assert!(second.stop(PATIENCE).unwrap());
    first.stop(PATIENCE).unwrap();
}

#[test]
fn eight_starts_at_once_give_one_engine() {
    let (_folder, config) = setup(&[("FAKE_DELAY", "0.5")]);
    let engines: Vec<_> = std::thread::scope(|s| {
        let all: Vec<_> = (0..8).map(|_| s.spawn(|| ensure(&config).unwrap())).collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    });
    assert_eq!(engines.iter().filter(|e| !e.attached).count(), 1);
    assert_eq!(starts(&config.data_dir), 1);
    for mut engine in engines {
        engine.stop(PATIENCE).unwrap();
    }
}

#[test]
fn a_stranger_on_the_port_is_left_alone() {
    let (_folder, config) = setup(&[]);
    let (_other, other_folder) = setup(&[]);
    let mut stranger = ensure(&Config { port: config.port, ..other_folder }).unwrap();
    let mut engine = ensure(&config).unwrap();
    assert!(!engine.attached, "it answers /api/health, but has another data folder");
    assert_ne!(engine.record.port, config.port);
    assert!(matches!(stranger.state(), State::Ready(_)), "still there");
    engine.stop(PATIENCE).unwrap();
    stranger.stop(PATIENCE).unwrap();
}

#[test]
fn another_version_is_reported_and_can_be_replaced() {
    let (_folder, config) = setup(&[]);
    let mut old = ensure(&config).unwrap();
    let new = Config { app_version: "2".into(), ..config.clone() };
    assert!(matches!(ensure(&new), Err(Error::OtherVersion(_, v)) if v == "1"));
    find(&config).unwrap().stop(PATIENCE).unwrap();
    old.stop(PATIENCE).unwrap();
    let mut engine = ensure(&new).unwrap();
    assert_eq!(version(&mut engine), "2");
    engine.stop(PATIENCE).unwrap();
}

#[test]
fn a_failed_start_tells_why() {
    let (_folder, config) = setup(&[("FAKE_CRASH", "1")]);
    let t = Instant::now();
    match ensure(&config) {
        Err(Error::Died { code, log }) => {
            assert_eq!(code, Some(1));
            assert!(log.contains("the model folder is missing"), "{log}");
        }
        other => panic!("{other:?}"),
    }
    assert!(t.elapsed() < START_TIMEOUT, "not only after the timeout");
    assert!(find(&config).is_none());
}

#[test]
fn a_stubborn_engine_and_its_helper_are_ended() {
    let (_folder, config) = setup(&[("FAKE_STUBBORN", "1")]);
    let mut engine = ensure(&config).unwrap();
    let helper: u32 = fs::read_to_string(config.data_dir.join("helper")).unwrap().parse().unwrap();
    assert!(alive(helper));
    assert!(!engine.stop(Duration::from_millis(500)).unwrap());
    assert!(ends(engine.record.pid) && ends(helper));
}

#[test]
fn a_stale_record_is_ignored() {
    let (_folder, config) = setup(&[]);
    // Our own process id with a wrong start time: what a reused id looks like
    let record = format!(
        r#"{{"pid":{},"started_sec":1,"port":{},"app_version":"1","scope":null,"group":null}}"#,
        std::process::id(),
        config.port
    );
    fs::write(config.data_dir.join("engine.json"), record).unwrap();
    assert!(find(&config).is_none());
    let mut engine = ensure(&config).unwrap();
    assert!(!engine.attached);
    engine.stop(PATIENCE).unwrap();
}

/// Not even a stand-in that does not want to end, and its helper.
#[test]
fn a_failed_test_leaves_nothing_running() {
    let (folder, config) = setup(&[("FAKE_STUBBORN", "1")]);
    let engine = ensure(&config).unwrap();
    let helper: u32 = fs::read_to_string(config.data_dir.join("helper")).unwrap().parse().unwrap();
    let failed = std::thread::spawn(move || {
        let _folder = folder;
        panic!("as a failed test does");
    });
    assert!(failed.join().is_err());
    assert!(ends(engine.record.pid) && ends(helper));
}

#[test]
fn never_port_8001() {
    let (_folder, config) = setup(&[]);
    let config = Config { port: FORBIDDEN_PORT, ..config };
    assert!(matches!(ensure(&config), Err(Error::ForbiddenPort)));
}

#[test]
fn starts_again_right_after_a_stop() {
    let (_folder, config) = setup(&[]);
    for round in 1..=4 {
        let mut engine = ensure(&config).unwrap();
        assert!(!engine.attached);
        assert!(engine.stop(PATIENCE).unwrap());
        assert_eq!(starts(&config.data_dir), round);
    }
}

/// As a developer does it: `python main.py --port … --data-dir …` in a terminal.
fn by_hand(config: &Config) -> Child {
    let arguments =
        [STAND_IN.into(), "--port".into(), config.port.to_string(), "--data-dir".into(), config.data_dir.display().to_string()];
    let mut child = Command::new("python3").args(arguments).spawn().unwrap();
    let end = Instant::now() + PATIENCE;
    while TcpStream::connect(("127.0.0.1", config.port)).is_err() {
        assert!(Instant::now() < end && child.try_wait().unwrap().is_none());
        std::thread::sleep(Duration::from_millis(50));
    }
    child
}

#[test]
fn an_engine_started_by_hand_on_this_folder_is_used() {
    let (_folder, config) = setup(&[]);
    let mut child = by_hand(&config);
    let mut engine = ensure(&config).unwrap();
    assert!(engine.attached && engine.is_by_hand());
    assert_eq!(engine.record.pid, child.id());
    assert_eq!(starts(&config.data_dir), 1);
    assert!(engine.stop(PATIENCE).unwrap());
    child.wait().unwrap();
    assert!(matches!(engine.state(), State::Gone));
}

#[test]
fn one_started_by_hand_on_another_folder_is_not() {
    let ((_folder, config), (_other, other)) = (setup(&[]), setup(&[]));
    let mut child = by_hand(&Config { port: config.port, ..other });
    assert!(find(&config).is_none());
    let mut engine = ensure(&config).unwrap();
    assert!(!engine.attached && !engine.is_by_hand());
    engine.stop(PATIENCE).unwrap();
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn an_engine_without_pid_and_folder_in_its_health_works_too() {
    let (_folder, config) = setup(&[("FAKE_OLD", "1")]);
    let mut first = ensure(&config).unwrap();
    assert!(ensure(&config).unwrap().attached);
    assert!(first.stop(PATIENCE).unwrap());
}

/// Frozen, as it may be while it loads a model: busy. Only a missing process is an ended engine.
#[test]
fn no_answer_is_not_the_end() {
    let (_folder, config) = setup(&[]);
    let mut engine = ensure(&config).unwrap();
    let signal =
        |name: &str| assert!(Command::new("kill").args([name, &engine.record.pid.to_string()]).status().unwrap().success());
    signal("-STOP");
    let mut attached = find(&config).unwrap();
    assert!(matches!(attached.state(), State::Busy));
    signal("-CONT");
    assert!(matches!(attached.state(), State::Ready(_)));
    signal("-KILL");
    assert!(ends(engine.record.pid));
    assert!(matches!(attached.state(), State::Gone));
    // Our own child can be waited for once its last thread has ended, which is a little later
    assert!(comes_true(|| matches!(engine.state(), State::Gone)));
    engine.stop(PATIENCE).unwrap();
}

/// Without a scope: always behind the rest, and it says that it cannot switch.
#[test]
fn without_systemd_it_runs_at_low_priority() {
    let (_folder, config) = setup(&[]);
    let mut engine = ensure(&Config { use_scope: false, ..config }).unwrap();
    assert!(engine.record.scope.is_none());
    // SAFETY: query only the priority of the stand-in we just started.
    let nice = unsafe { libc::getpriority(libc::PRIO_PROCESS, engine.record.pid as _) };
    assert!(nice >= 10, "{nice}");
    assert!(!engine.set_background(true).unwrap());
    assert!(engine.stop(PATIENCE).unwrap());
}

/// Processor time of a process in seconds.
fn used(pid: u32) -> f64 {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
    let fields: Vec<&str> = stat.rsplit_once(')').unwrap().1.split_whitespace().collect();
    (fields[11].parse::<f64>().unwrap() + fields[12].parse::<f64>().unwrap()) / 100.0
}

/// On one core with a busy rival (the "game"): about half each, then almost nothing for the engine, then half again.
/// A load test: it measures shares of a core, which other tests and programs on that core change. `cargo test` leaves it
/// out; `crates/check-head.sh` runs it alone, in its step `load`.
#[test]
#[ignore = "load test, run alone: cargo test -p uk-engine --test supervisor -- --ignored --test-threads 1"]
fn background_gives_way_and_comes_back() {
    let (_folder, config) = setup(&[("FAKE_SPIN", "3")]);
    let mut engine = ensure(&config).unwrap();
    if engine.record.scope.is_none() {
        eprintln!("skipped: no user systemd here");
        assert!(!engine.set_background(true).unwrap(), "and it says so");
        engine.stop(PATIENCE).unwrap();
        return;
    }
    // In a scope of its own, with the same weight: desktops raise the weight of some apps' scopes a hundredfold.
    let mut rival = Command::new("systemd-run")
        .args(["--user", "--scope", "--quiet", "--collect", "taskset", "-c", "3", "sh", "-c", "while :; do :; done"])
        .spawn()
        .unwrap();
    let share = |seconds: f64| {
        let before = used(engine.record.pid);
        std::thread::sleep(Duration::from_secs_f64(seconds));
        (used(engine.record.pid) - before) / seconds
    };
    std::thread::sleep(Duration::from_millis(300));
    let normal = share(2.0);
    assert!(engine.set_background(true).unwrap());
    std::thread::sleep(Duration::from_millis(300));
    let background = share(2.0);
    assert!(engine.set_background(false).unwrap());
    // The scheduler takes up to 3 s; longer when a program of a desktop app, with more weight, comes to this core
    let switched = Instant::now();
    let mut again = 0.0;
    while again < normal / 2.0 && switched.elapsed() < Duration::from_secs(30) {
        again = share(0.5);
    }
    let took = switched.elapsed().as_secs_f64();
    rival.kill().unwrap();
    rival.wait().unwrap();
    engine.stop(PATIENCE).unwrap();
    println!("share of the core: normal {normal:.2}, background {background:.2}, {again:.2} again after {took:.1} s");
    assert!(background < 0.1 && background < normal / 3.0 && again >= normal / 2.0);
}
