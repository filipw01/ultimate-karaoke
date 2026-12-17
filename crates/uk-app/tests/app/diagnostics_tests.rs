//! Not from C#: Ultrastar DJ leaves this to Serilog and has no tests of it. The limits and names are DJ's.

use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use chrono::{NaiveDate, NaiveDateTime};
use log::{Level, Log, Record};
use uk_app::diagnostics::{AppLog, Hang, HangWatch, Memory, crash_reports, log_faults, newest_log, without_secrets};
use uk_store::documents::{SongbookDocument, UsdbDocument};

fn at(day: u32) -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 12, day).unwrap().and_hms_opt(20, 15, 0).unwrap()
}

fn files(folder: &Path) -> Vec<String> {
    let mut files: Vec<_> =
        fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
    files.sort();
    files
}

#[test]
fn log_a_file_for_each_day_the_last_seven_files_stay() {
    let folder = tempfile::tempdir().unwrap();
    for other in ["notes.txt", "app-notes.log", "app-2026-12-01.txt"] {
        fs::write(folder.path().join(other), "").unwrap();
    }
    let log = AppLog::new(folder.path());
    // Nobody closed the app in all these days.
    for day in 1..=9 {
        log.write(at(day), "one").unwrap();
        log.write(at(day), "two").unwrap();
    }
    let days: Vec<_> = (3..=9).map(|day| format!("app-2026-12-0{day}.log")).collect();
    assert_eq!(
        days,
        files(folder.path()).into_iter().filter(|name| name.starts_with("app-2") && name.ends_with("log")).collect::<Vec<_>>()
    );
    assert_eq!(7 + 3, files(folder.path()).len(), "other files are left alone");
    assert_eq!("one\ntwo\n", fs::read_to_string(folder.path().join("app-2026-12-09.log")).unwrap());
    assert_eq!(Some(folder.path().join("app-2026-12-09.log")), newest_log(folder.path()));
}

#[test]
fn log_a_full_file_is_followed_by_another_and_the_oldest_goes() {
    let folder = tempfile::tempdir().unwrap();
    let log = AppLog::with_limits(folder.path(), 20, 3);
    log.write(at(1), "yesterday").unwrap();
    for _ in 0..8 {
        log.write(at(2), "123456789").unwrap();
    }
    assert_eq!(["app-2026-12-02_001.log", "app-2026-12-02_002.log", "app-2026-12-02_003.log"], files(folder.path())[..]);

    // The next start goes on where the last one ended.
    drop(log);
    let log = AppLog::with_limits(folder.path(), 20, 3);
    log.write(at(2), "again").unwrap();
    assert_eq!(Some(folder.path().join("app-2026-12-02_004.log")), newest_log(folder.path()));
    log.write(at(2), "again").unwrap();
    assert_eq!(3, files(folder.path()).len());
}

#[test]
fn log_without_its_folder_the_app_goes_on() {
    let folder = tempfile::tempdir().unwrap();
    let log = AppLog::new(&folder.path().join("gone"));
    assert!(log.write(at(1), "a line").is_err());
    say(&log, "uk_app::desk", Level::Error, "A line");
    assert_eq!(None, newest_log(&folder.path().join("gone")));
}

fn say(log: &AppLog, target: &str, level: Level, message: &str) {
    log.log(&Record::builder().target(target).level(level).args(format_args!("{message}")).build());
}

#[test]
fn log_a_line_says_when_and_who_and_other_libraries_are_heard_when_something_is_wrong() {
    let folder = tempfile::tempdir().unwrap();
    let log = AppLog::new(folder.path());
    say(&log, "uk_media::follower", Level::Debug, "drift 12 ms");
    say(&log, "ultimate_karaoke::sound", Level::Info, "GET /api/library?pin=4711&v=3");
    say(&log, "hyper::proto", Level::Info, "nobody wants to know");
    say(&log, "hyper::proto", Level::Warn, "connection lost");
    say(&log, "uk_media", Level::Trace, "a frame");

    let text = fs::read_to_string(newest_log(folder.path()).unwrap()).unwrap();
    let lines: Vec<&str> = text.lines().map(|line| &line["2026-12-17 20:15:00.123 ".len()..]).collect();
    let expected = [
        "DEBUG uk_media::follower: drift 12 ms",
        "INFO  ultimate_karaoke::sound: GET /api/library?pin=•••&v=3",
        "WARN  hyper::proto: connection lost",
    ];
    assert_eq!(expected, lines[..]);
    let when = NaiveDateTime::parse_from_str(&text[..23], "%Y-%m-%d %H:%M:%S%.3f");
    assert!(when.is_ok(), "the day too: a few lines may be all somebody sends");
}

#[test]
fn secrets_are_masked_wherever_they_stand() {
    for (text, expected) in [
        ("/api/state?pin=4711&client=abc", "/api/state?pin=•••&client=abc"),
        ("X-Pin: 4711", "X-Pin: •••"),
        (r#"{"pin":"4711","port":4747}"#, r#"{"pin":"•••","port":4747}"#),
        (r#"password: Some("two words"), done"#, r#"password: Some("•••"), done"#),
        ("user=ala&pass=kot&login=Login", "user=ala&pass=•••&login=Login"),
        ("PASSWORD = kot, and more", "PASSWORD = •••, and more"),
        ("Cookie: a=b; c=d\nnext", "Cookie: •••\nnext"),
        ("Authorization: Bearer ab.cd", "Authorization: •••"),
        (
            "HTTP error 403 (https://rr3---sn-x.googlevideo.com/videoplayback?expire=1&ip=192.0.2.1&sig=AB%3D) again",
            "HTTP error 403 (https://rr3---sn-x.googlevideo.com••• again",
        ),
        ("url='https://manifest.googlevideo.com/api/ip/192.0.2.1/x' ok", "url='https://manifest.googlevideo.com•••' ok"),
        ("two: pin=1 pin=2", "two: pin=••• pin=•••"),
    ] {
        assert_eq!(expected, without_secrets(text));
    }
}

#[test]
fn secrets_what_only_looks_like_one_stays() {
    for text in [
        "Songbook listening on port 4747 (PIN off)",
        "pin_enabled: true",
        "spin=3 passed: 4 the pin is wrong",
        "The password was refused",
        "googlevideo.com answered",
        "Żółta łódź: 100 %, pin=",
        "",
    ] {
        assert_eq!(text, without_secrets(text));
    }
}

#[test]
fn secrets_of_the_settings_do_not_get_into_a_log() {
    let songbook = SongbookDocument { pin: "4711".into(), ..SongbookDocument::default() };
    let usdb = UsdbDocument { username: Some("ala".into()), password: Some("kot\"ek".into()), ..UsdbDocument::default() };
    let json = [serde_json::to_string(&songbook).unwrap(), serde_json::to_string(&usdb).unwrap()].join("\n");
    for text in [format!("{songbook:?}"), format!("{usdb:?}"), json] {
        let clean = without_secrets(&text);
        assert!(!clean.contains("4711") && !clean.contains("kot") && !clean.contains("ek\""), "{clean}");
    }
}

#[test]
fn memory_the_app_its_pages_and_what_it_started() {
    let mb = |mb: u64| mb << 20;
    let processes = [
        (10, Some(1), "ultimate-karaoke", mb(300)),
        (11, Some(10), "WebKitWebProces", mb(200)),
        (12, Some(10), "bwrap", mb(1)),
        (13, Some(12), "WebKitNetworkPr", mb(50)),
        (14, Some(10), "python3", mb(900)),
        (15, Some(14), "ffmpeg", mb(40)),
        (20, Some(1), "firefox", mb(4000)),
        (21, Some(22), "a circle", mb(1)),
        (22, Some(21), "a circle", mb(1)),
        (1, None, "systemd", mb(10)),
    ];
    let memory = Memory::of(10, processes);
    assert_eq!(Memory { app: mb(300), pages: mb(250), helpers: mb(941) }, memory);
    assert_eq!("app 300 MB, pages 250 MB, helpers 941 MB", memory.to_string());
}

#[test]
fn memory_of_this_program() {
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "diagnostics_tests::waits_to_be_stopped", "--ignored"])
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let memory = Memory::now().unwrap();
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(memory.app > 1 << 20 && memory.helpers > 1 << 20, "{memory}");
}

#[test]
#[ignore = "only a child of the test above"]
fn waits_to_be_stopped() {
    std::thread::sleep(Duration::from_secs(10));
}

#[test]
fn hang_watch_asks_again_after_an_answer_and_ends_with_whom_it_watches() {
    let (asked, hears) = std::sync::mpsc::channel();
    let watch = HangWatch::start("The test", move |_| asked.send(()).is_ok()).unwrap();
    let second = Duration::from_secs(5);
    hears.recv_timeout(second).unwrap();
    assert!(hears.recv_timeout(Duration::from_millis(1500)).is_err(), "not before it has answered");
    watch.answered();
    hears.recv_timeout(second).unwrap();
    drop(hears);
    watch.answered();
}

#[test]
fn hang_is_told_once_and_again_when_it_is_over() {
    let sec = Duration::from_secs;
    let mut hang = Hang::default();
    assert_eq!((true, None), hang.check(sec(1)));
    assert_eq!(None, hang.answered(sec(1)));
    assert_eq!((true, None), hang.check(sec(2)));
    // Asked once, however long it takes.
    assert_eq!((false, None), hang.check(sec(3)));
    assert_eq!((false, None), hang.check(sec(4)), "two seconds are nothing yet");
    assert_eq!((false, Some(sec(3))), hang.check(sec(5)));
    assert_eq!((false, None), hang.check(sec(6)));
    assert_eq!(Some(sec(5)), hang.answered(sec(7)));
    assert_eq!((true, None), hang.check(sec(8)));
    assert_eq!(None, hang.answered(sec(8)));
}

#[test]
fn hang_a_computer_that_slept_is_none() {
    let sec = Duration::from_secs;
    let mut hang = Hang::default();
    hang.check(sec(1));
    assert_eq!((false, None), hang.check(sec(30_000)));
    assert_eq!((false, None), hang.check(sec(30_001)));
    assert_eq!(None, hang.answered(sec(30_001)));
}

#[test]
fn crash_reports_of_this_program_the_newest_first() {
    let folder = tempfile::tempdir().unwrap();
    let names = ["ultimate-karaoke-2026-12-01.ips", "ultimate-karaoke-2026-12-03.crash", "ultimate-karaoke.txt", "Safari-1.ips"];
    for (age, name) in names.iter().enumerate() {
        let file = fs::File::create(folder.path().join(name)).unwrap();
        file.set_modified(SystemTime::now() - Duration::from_secs(60 * age as u64)).unwrap();
    }
    let found = crash_reports(folder.path(), "ultimate-karaoke");
    assert_eq!([folder.path().join(names[0]), folder.path().join(names[1])], found[..]);
    assert!(crash_reports(&folder.path().join("gone"), "ultimate-karaoke").is_empty());
}

#[test]
fn faults_on_any_thread_are_told() {
    let told = Arc::new(Mutex::new(Vec::new()));
    log_faults({
        let told = told.clone();
        move |what| told.lock().unwrap().push(what.to_owned())
    });
    let ended = std::thread::spawn(|| panic!("invented fault, pin=4711")).join();
    assert!(ended.is_err());
    let told = told.lock().unwrap();
    let fault = told.iter().find(|what| what.contains("invented fault")).unwrap();
    assert!(fault.contains("pin=•••") && fault.contains("diagnostics_tests.rs"), "{fault}");
}
