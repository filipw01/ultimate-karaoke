//! The supervisor against a stand-in engine (tests/fake_engine.py). No models, no real data folder.

use std::{
    fs,
    net::TcpListener,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use s6_engine::{Config, Error, FORBIDDEN_PORT, ensure, health, log_path, running};

const PATIENCE: Duration = Duration::from_secs(5);

fn setup(name: &str, environment: &[(&str, &str)]) -> Config {
    let data_dir = std::env::temp_dir().join(format!("s6-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&data_dir);
    fs::create_dir_all(&data_dir).unwrap();
    let port = TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap().port();
    let mut command = vec!["/usr/bin/env".to_string()];
    command.extend(environment.iter().map(|(k, v)| format!("{k}={v}")));
    command.extend(["python3".into(), concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fake_engine.py").into()]);
    Config { command, working_dir: "/".into(), data_dir, port, app_version: "1".into(), start_timeout: Duration::from_secs(15), memory_max: None }
}

fn starts(dir: &Path) -> usize {
    fs::read(dir.join("starts")).map_or(0, |b| b.len())
}

fn alive(pid: i32) -> bool {
    fs::read_to_string(PathBuf::from(format!("/proc/{pid}/stat"))).is_ok_and(|s| !s.contains(") Z "))
}

#[test]
fn starts_logs_and_stops() {
    let config = setup("start", &[]);
    let mut engine = ensure(&config).unwrap();
    assert!(!engine.attached);
    assert_eq!(engine.record.port, config.port);
    assert_eq!(engine.health().unwrap().version, "1");
    assert!(fs::read_to_string(log_path(&config.data_dir)).unwrap().contains("fake engine → starting"));
    assert!(engine.stop(PATIENCE).unwrap(), "SIGTERM is enough");
    assert!(!alive(engine.record.pid));
    assert!(running(&config.data_dir).is_none());
}

#[test]
fn a_second_start_attaches_and_may_stop_it() {
    let config = setup("attach", &[]);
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
    let config = setup("race", &[("FAKE_DELAY", "0.5")]);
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
    let config = setup("stranger", &[]);
    let other_folder = setup("stranger-other", &[]);
    let mut stranger = ensure(&Config { port: config.port, ..other_folder }).unwrap();
    let mut engine = ensure(&config).unwrap();
    assert!(!engine.attached, "it answers /api/health, but has another data folder");
    assert_ne!(engine.record.port, config.port);
    assert!(health(config.port, PATIENCE).is_some(), "still there");
    engine.stop(PATIENCE).unwrap();
    stranger.stop(PATIENCE).unwrap();
}

#[test]
fn another_version_is_reported_and_can_be_replaced() {
    let config = setup("version", &[]);
    let mut old = ensure(&config).unwrap();
    let new = Config { app_version: "2".into(), ..config.clone() };
    assert!(matches!(ensure(&new), Err(Error::OtherVersion(_, v)) if v == "1"));
    running(&config.data_dir).unwrap().stop(PATIENCE).unwrap();
    old.stop(PATIENCE).unwrap();
    let mut engine = ensure(&new).unwrap();
    assert_eq!(engine.health().unwrap().version, "2");
    engine.stop(PATIENCE).unwrap();
}

#[test]
fn a_failed_start_tells_why() {
    let config = setup("crash", &[("FAKE_CRASH", "1")]);
    let t = Instant::now();
    match ensure(&config) {
        Err(Error::Died { code, log }) => {
            assert_eq!(code, Some(1));
            assert!(log.contains("the model folder is missing"), "{log}");
        }
        other => panic!("{other:?}"),
    }
    assert!(t.elapsed() < Duration::from_secs(5), "not only after the timeout");
    assert!(running(&config.data_dir).is_none());
}

#[test]
fn a_stubborn_engine_and_its_helper_are_ended() {
    let config = setup("stubborn", &[("FAKE_STUBBORN", "1")]);
    let mut engine = ensure(&config).unwrap();
    let helper: i32 = fs::read_to_string(config.data_dir.join("helper")).unwrap().parse().unwrap();
    assert!(alive(helper));
    assert!(!engine.stop(Duration::from_millis(500)).unwrap());
    std::thread::sleep(Duration::from_millis(100));
    assert!(!alive(engine.record.pid) && !alive(helper));
}

#[test]
fn a_stale_record_is_ignored() {
    let config = setup("stale", &[]);
    // Our own process id with a wrong start time: what a reused id looks like
    let record = format!(r#"{{"pid":{},"started_ticks":1,"port":{},"app_version":"1","scope":null}}"#, std::process::id(), config.port);
    fs::write(config.data_dir.join("engine.json"), record).unwrap();
    assert!(running(&config.data_dir).is_none());
    let mut engine = ensure(&config).unwrap();
    assert!(!engine.attached);
    engine.stop(PATIENCE).unwrap();
}

#[test]
fn never_port_8001() {
    let config = Config { port: FORBIDDEN_PORT, ..setup("forbidden", &[]) };
    assert!(matches!(ensure(&config), Err(Error::ForbiddenPort)));
}

#[test]
fn starts_again_right_after_a_stop() {
    let config = setup("again", &[]);
    for round in 1..=4 {
        let mut engine = ensure(&config).unwrap();
        assert!(!engine.attached);
        assert!(engine.stop(PATIENCE).unwrap());
        assert_eq!(starts(&config.data_dir), round);
    }
}

/// Processor time of a process in seconds.
fn used(pid: i32) -> f64 {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
    let fields: Vec<&str> = stat.rsplit_once(')').unwrap().1.split_whitespace().collect();
    (fields[11].parse::<f64>().unwrap() + fields[12].parse::<f64>().unwrap()) / 100.0
}

/// On one core with a busy rival (the "game"): about half each, then almost nothing for the engine, then half again.
#[test]
fn background_gives_way_and_comes_back() {
    let config = setup("background", &[("FAKE_SPIN", "3")]);
    let mut engine = ensure(&config).unwrap();
    if engine.record.scope.is_none() {
        eprintln!("skipped: no user systemd here");
        assert!(!engine.set_background(true).unwrap(), "and it says so");
        engine.stop(PATIENCE).unwrap();
        return;
    }
    // In a scope of its own, with the same weight: desktops raise the weight of some apps' scopes a hundredfold.
    let mut rival = std::process::Command::new("systemd-run")
        .args(["--user", "--scope", "--quiet", "--collect", "taskset", "-c", "3", "sh", "-c", "while :; do :; done"])
        .spawn()
        .unwrap();
    let share = || {
        std::thread::sleep(Duration::from_millis(300));
        let before = used(engine.record.pid);
        std::thread::sleep(Duration::from_secs(2));
        (used(engine.record.pid) - before) / 2.0
    };
    let normal = share();
    assert!(engine.set_background(true).unwrap());
    let background = share();
    assert!(engine.set_background(false).unwrap());
    let again = share();
    rival.kill().unwrap();
    rival.wait().unwrap();
    engine.stop(PATIENCE).unwrap();
    println!("share of the core: normal {normal:.2}, background {background:.2}, normal again {again:.2}");
    assert!(background < 0.1 && background < normal / 3.0 && again > background * 3.0);
}
