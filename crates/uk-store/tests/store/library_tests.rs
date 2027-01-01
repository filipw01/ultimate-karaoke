//! The library over real folders, and the watcher.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use tempfile::TempDir;
use uk_core::songs::{Song, SongRepository, SongSource, UsdbCatalog, UsdbCatalogEntry};
use uk_store::documents::{Document, SourcesDocument};
use uk_store::{
    BurstTiming, ChartChanges, JsonSettingsStore, Library, LibraryEvent, LibraryTiming, OnLibraryEvent, SqliteSongRepository,
    SqliteUsdbCatalog,
};

use crate::{chart, open, temp_dir, titles, write};

const SOURCE: &str = "src";

type Events = Arc<Mutex<Vec<LibraryEvent>>>;

/// A song folder with two songs, and the app's data beside it.
struct World {
    dir: TempDir,
}

struct Running {
    library: Library,
    events: Events,
}

impl World {
    fn new() -> Self {
        let world = Self { dir: temp_dir() };
        world.write("Abba/Abba.txt", chart("Abba", "Waterloo"));
        world.write("Blur/Blur.txt", chart("Blur", "Song 2"));
        let sources = vec![SongSource::local_folder(SOURCE, world.songs().to_string_lossy())];
        SourcesDocument { sources, usdb_hidden: false }.save(&world.settings()).unwrap();
        world
    }

    fn songs(&self) -> PathBuf {
        self.dir.path().join("songs")
    }

    fn path(&self, inside: &str) -> PathBuf {
        self.songs().join(inside)
    }

    fn id(&self, inside: &str) -> String {
        format!("{SOURCE}::{}", self.path(inside).display())
    }

    fn write(&self, inside: &str, content: impl AsRef<[u8]>) -> PathBuf {
        write(self.path(inside), content)
    }

    fn settings(&self) -> JsonSettingsStore {
        JsonSettingsStore::new(self.dir.path())
    }

    fn repository(&self) -> SqliteSongRepository {
        SqliteSongRepository::new(open(&self.dir.path().join("library.db")))
    }

    fn start(&self) -> Running {
        let events = Events::default();
        let on_event = {
            let events = events.clone();
            Box::new(move |event| events.lock().unwrap().push(event))
        };
        Running { library: self.open(on_event), events }
    }

    fn open(&self, on_event: OnLibraryEvent) -> Library {
        let timing = LibraryTiming {
            check_every: Duration::from_millis(100),
            burst: BurstTiming { quiet: Duration::from_millis(60), at_most: Duration::from_millis(500) },
        };
        let database = open(&self.dir.path().join("library.db"));
        let repository = SqliteSongRepository::new(database.clone());
        let usdb = Arc::new(SqliteUsdbCatalog::new(database));
        Library::open(self.settings(), repository, usdb, timing, on_event).unwrap()
    }

    /// Started, scanned and watching, with the events until then forgotten.
    fn start_with_two_songs(&self) -> Running {
        let running = self.start();
        running.wait("the first scan", |r| r.titles() == ["Waterloo", "Song 2"] && r.library.is_watched(SOURCE));
        running.wait("its event", |r| r.saw(|e| *e == LibraryEvent::Changed));
        running.events.lock().unwrap().clear();
        running
    }
}

impl Running {
    fn titles(&self) -> Vec<String> {
        titles(&self.library.songs()).into_iter().map(str::to_owned).collect()
    }

    /// For the tests of file names in another case, which run on Linux only.
    #[cfg(target_os = "linux")]
    fn sound_of_abba(&self) -> PathBuf {
        self.library.songs()[0].audio_path.as_deref().unwrap().into()
    }

    fn saw(&self, event: impl Fn(&LibraryEvent) -> bool) -> bool {
        self.events.lock().unwrap().iter().any(event)
    }

    fn chart_changes(&self) -> Vec<ChartChanges> {
        let events = self.events.lock().unwrap();
        events
            .iter()
            .filter_map(|e| if let LibraryEvent::ChartsChanged(changes) = e { Some(changes.clone()) } else { None })
            .collect()
    }

    #[track_caller]
    fn wait(&self, what: &str, done: impl Fn(&Self) -> bool) {
        let give_up_at = Instant::now() + Duration::from_secs(20);
        while !done(self) {
            assert!(Instant::now() < give_up_at, "{what} never happened: {:?} {:?}", self.titles(), self.events.lock().unwrap());
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[track_caller]
    fn wait_for_titles(&self, expected: &[&str]) {
        self.wait(&format!("{expected:?}"), |r| r.titles() == expected);
    }
}

/// Long enough for several checks and any burst.
fn a_while() {
    std::thread::sleep(Duration::from_millis(700));
}

fn scan(library: &Library) -> Result<(), uk_core::songs::StoreError> {
    library.rescan(SOURCE, |_| {}, &AtomicBool::new(false))
}

// --- Start ---

#[test]
fn folder_without_known_songs_is_scanned_at_start_and_not_again() {
    let world = World::new();
    drop(world.start_with_two_songs());
    // Changed while the app is closed: a start does not look.
    world.write("Cher/Cher.txt", chart("Cher", "Believe"));

    // FSEvents can deliver a batch of earlier writes to a newly attached watcher.
    // Let this write settle while the library is still closed.
    #[cfg(target_os = "macos")]
    a_while();
    let again = world.start();

    assert_eq!(["Waterloo", "Song 2"], again.titles().as_slice());
    a_while();
    assert_eq!(["Waterloo", "Song 2"], again.titles().as_slice());
    scan(&again.library).unwrap();
    assert_eq!(["Waterloo", "Song 2", "Believe"], again.titles().as_slice());
}

#[test]
fn upgraded_library_is_rescanned() {
    let world = World::new();
    drop(world.start_with_two_songs());
    let database = rusqlite::Connection::open(world.dir.path().join("library.db")).unwrap();
    database
        .execute_batch("UPDATE songs SET tags = NULL; ALTER TABLE songs DROP COLUMN creator_session; ALTER TABLE songs DROP COLUMN voice1; ALTER TABLE songs DROP COLUMN voice2; PRAGMA user_version = 5;")
        .unwrap();
    drop(database);
    write(world.path("Abba/.ultimate-karaoke"), "0123456789ab");

    let upgraded = world.start();

    upgraded.wait("the rescan", |r| r.library.songs()[0].creator_session.as_deref() == Some("0123456789ab"));
}

/// Version 7 has no new column, but the paths in an older library are those the charts name.
#[cfg(target_os = "linux")]
#[test]
fn a_library_from_before_names_in_another_case_finds_the_files() {
    let world = World::new();
    write(world.path("Abba/A.MP3"), "x");
    drop(world.start_with_two_songs());
    let database = rusqlite::Connection::open(world.dir.path().join("library.db")).unwrap();
    database
        .execute_batch("UPDATE songs SET audio_path = replace(audio_path, 'A.MP3', 'a.mp3'); ALTER TABLE songs DROP COLUMN voice1; ALTER TABLE songs DROP COLUMN voice2; PRAGMA user_version = 6;")
        .unwrap();
    drop(database);

    let upgraded = world.start();

    upgraded.wait("the rescan", |r| r.sound_of_abba() == world.path("Abba/A.MP3"));
}

#[test]
fn folder_missing_at_start_keeps_its_songs_greyed() {
    let world = World::new();
    drop(world.start_with_two_songs());
    fs::rename(world.songs(), world.dir.path().join("unplugged")).unwrap();

    let running = world.start();

    assert!(!running.library.is_available(SOURCE));
    assert_eq!(2, running.library.songs().len());
    let told = LibraryEvent::SourceMissing { label: "songs".into(), songs: 2, at_start: true };
    running.wait("the message", |r| r.saw(|e| *e == told));
}

// --- Following the folders ---

#[test]
fn written_chart_updates_its_row() {
    let world = World::new();
    let running = world.start_with_two_songs();

    world.write("Blur/Blur.txt", chart("Blur", "Parklife"));
    running.wait_for_titles(&["Waterloo", "Parklife"]);
    world.write("Cher/Cher.txt", chart("Cher", "Believe"));
    running.wait_for_titles(&["Waterloo", "Parklife", "Believe"]);

    running.wait("two events", |r| r.chart_changes().len() == 2);
    let changes = running.chart_changes();
    assert_eq!((vec!["Parklife"], 0), (titles(&changes[0].updated), changes[0].removed.len()));
    assert_eq!((vec!["Believe"], 0), (titles(&changes[1].updated), changes[1].removed.len()));
    // In the database, too.
    assert_eq!(*running.library.songs(), world.repository().all().unwrap());
}

#[test]
fn save_with_many_events_is_one_update() {
    let world = World::new();
    let running = world.start_with_two_songs();

    // As editors and the engine save: a temporary file, written in pieces, renamed over the old one.
    let path = world.path("Blur/Blur.txt");
    for _ in 0..5 {
        let temporary = world.write("Blur/Blur.txt.tmp", "#TITLE:");
        fs::write(&temporary, chart("Blur", "Parklife")).unwrap();
        fs::rename(&temporary, &path).unwrap();
    }

    running.wait_for_titles(&["Waterloo", "Parklife"]);
    a_while();
    assert_eq!(1, running.chart_changes().len());
}

/// A song folder that is copied slowly: the chart is read before its sound is there.
#[cfg(target_os = "linux")]
#[test]
fn a_file_in_another_case_that_comes_later_is_found() {
    let world = World::new();
    let running = world.start_with_two_songs();
    assert_eq!(world.path("Abba/a.mp3"), running.sound_of_abba());

    write(world.path("Abba/A.mp3"), "x");
    running.wait("the sound", |r| r.sound_of_abba() == world.path("Abba/A.mp3"));

    fs::rename(world.path("Abba/A.mp3"), world.path("Abba/a.MP3")).unwrap();
    running.wait("its new name", |r| r.sound_of_abba() == world.path("Abba/a.MP3"));
    assert!(running.chart_changes().iter().all(|c| c.removed.is_empty() && titles(&c.updated) == ["Waterloo"]));
}

#[test]
fn rewritten_but_equal_chart_is_no_change() {
    let world = World::new();
    let running = world.start_with_two_songs();

    world.write("Blur/Blur.txt", chart("Blur", "Song 2"));
    world.write("Blur/cover.jpg", "picture");
    world.write("Blur/readme.txt", "no song");

    a_while();
    assert_eq!(Vec::<LibraryEvent>::new(), *running.events.lock().unwrap());
}

#[test]
fn deleted_chart_and_folder_leave_the_library() {
    let world = World::new();
    let running = world.start_with_two_songs();

    fs::remove_file(world.path("Abba/Abba.txt")).unwrap();
    running.wait_for_titles(&["Song 2"]);
    running.wait("the event", |r| r.chart_changes().iter().any(|c| c.removed == [world.id("Abba/Abba.txt")]));
    // The last song, too: an emptied folder is not an unplugged drive.
    fs::remove_dir_all(world.path("Blur")).unwrap();
    fs::remove_dir_all(world.path("Abba")).unwrap();
    running.wait_for_titles(&[]);
    a_while();
    assert!(!running.saw(|e| matches!(e, LibraryEvent::SourceMissing { .. })));
}

#[test]
fn renamed_chart_and_folder_get_their_new_paths() {
    let world = World::new();
    let running = world.start_with_two_songs();

    fs::rename(world.path("Abba/Abba.txt"), world.path("Abba/Waterloo.txt")).unwrap();
    running.wait("the new file name", |r| r.library.songs()[0].id == world.id("Abba/Waterloo.txt"));
    fs::rename(world.path("Abba"), world.path("ABBA")).unwrap();
    running.wait("the new folder name", |r| r.library.songs()[0].id == world.id("ABBA/Waterloo.txt"));

    assert_eq!(["Waterloo", "Song 2"], running.titles().as_slice());
    // The new folder is watched as well.
    world.write("ABBA/Waterloo.txt", chart("Abba", "SOS"));
    running.wait_for_titles(&["SOS", "Song 2"]);
}

#[test]
fn export_that_gets_its_name_at_the_end_arrives_whole() {
    let world = World::new();
    let running = world.start_with_two_songs();

    let hidden = world.path(".Cher - Believe.export-1234");
    write(hidden.join(".ultimate-karaoke"), "0123456789ab");
    write(hidden.join("Cher - Believe.txt"), chart("Cher", "Believe"));
    a_while();
    assert_eq!(2, running.library.songs().len());
    fs::rename(&hidden, world.path("Cher - Believe")).unwrap();

    running.wait_for_titles(&["Waterloo", "Song 2", "Believe"]);
    assert_eq!(Some("0123456789ab".into()), running.library.songs()[2].creator_session);
}

#[test]
fn creator_session_file_updates_the_songs_of_its_folder() {
    let world = World::new();
    let running = world.start_with_two_songs();

    write(world.path("Blur/.ultimate-karaoke"), "0123456789ab");

    running.wait("the session", |r| r.library.songs()[1].creator_session.is_some());
    assert_eq!(None, running.library.songs()[0].creator_session);
}

/// A library and its song folders from before the session's file had its name of today.
#[test]
fn songs_from_before_keep_their_session() {
    let world = World::new();
    let old = write(world.path("Abba/.ultrastar-creator"), "0123456789ab");
    let session = |r: &Running| r.library.songs()[0].creator_session.as_deref() == Some("0123456789ab");
    let before = world.start_with_two_songs();
    before.wait("the session", session);
    drop(before);

    let after = world.start();
    assert!(session(&after), "as the database has it");
    after.wait("the watcher", |r| r.library.is_watched(SOURCE));
    world.write("Abba/Abba.txt", chart("Abba", "Waterloo again"));
    after.wait("the changed chart", |r| r.library.songs()[0].title == "Waterloo again");
    assert!(session(&after), "and as the folder has it");
    assert!(old.is_file());
}

#[test]
fn many_songs_at_once_all_arrive() {
    let world = World::new();
    let running = world.start_with_two_songs();

    for i in 0..300 {
        world.write(&format!("Copied {i}/deep/song.txt"), chart("Zappa", &format!("{i:03}")));
    }

    running.wait("all songs", |r| r.library.songs().len() == 302);
    assert!(running.chart_changes().len() < 30, "{}", running.chart_changes().len());
}

// --- Drives that come and go ---

#[test]
fn folder_that_goes_and_comes_back_is_greyed_then_rescanned() {
    let world = World::new();
    let running = world.start_with_two_songs();
    let elsewhere = world.dir.path().join("unplugged");

    fs::rename(world.songs(), &elsewhere).unwrap();
    let missing = LibraryEvent::SourceMissing { label: "songs".into(), songs: 2, at_start: false };
    running.wait("the message", |r| r.saw(|e| *e == missing));
    assert!(!running.library.is_available(SOURCE) && !running.library.is_reachable_now(SOURCE));
    assert!(!running.library.is_watched(SOURCE));
    assert_eq!(2, running.library.songs().len());
    assert!(scan(&running.library).is_err());
    assert_eq!(2, running.library.songs().len());

    // Changed on another computer.
    write(elsewhere.join("Cher/Cher.txt"), chart("Cher", "Believe"));
    fs::rename(&elsewhere, world.songs()).unwrap();
    let returned = LibraryEvent::SourceReturned { label: "songs".into(), songs: 3, rescanned: true };
    running.wait("the return", |r| r.saw(|e| *e == returned));
    assert!(running.library.is_available(SOURCE));
    assert_eq!(["Waterloo", "Song 2", "Believe"], running.titles().as_slice());

    // And followed again.
    world.write("Cher/Cher.txt", chart("Cher", "Strong Enough"));
    running.wait_for_titles(&["Waterloo", "Song 2", "Strong Enough"]);
}

#[test]
fn empty_mount_point_is_a_missing_drive() {
    let world = World::new();
    drop(world.start_with_two_songs());
    fs::rename(world.songs(), world.dir.path().join("unplugged")).unwrap();
    fs::create_dir(world.songs()).unwrap();

    let running = world.start();

    a_while();
    assert!(!running.library.is_available(SOURCE));
    assert_eq!(2, running.library.songs().len());
    // The host asks for it: then it is empty.
    scan(&running.library).unwrap();
    assert_eq!(0, running.library.songs().len());
    running.wait("availability", |r| r.library.is_available(SOURCE));
}

#[test]
fn folder_replaced_between_two_checks_is_read_again() {
    let world = World::new();
    let running = world.start_with_two_songs();
    let other = world.dir.path().join("other");
    write(other.join("Cher/Cher.txt"), chart("Cher", "Believe"));

    fs::rename(world.songs(), world.dir.path().join("old")).unwrap();
    fs::rename(&other, world.songs()).unwrap();

    running.wait_for_titles(&["Believe"]);
    world.write("Cher/Cher.txt", chart("Cher", "Strong Enough"));
    running.wait_for_titles(&["Strong Enough"]);
}

// --- Song Sources ---

#[test]
fn switched_off_source_leaves_and_catches_up_when_switched_on() {
    let world = World::new();
    let running = world.start_with_two_songs();

    running.library.set_enabled(SOURCE, false).unwrap();
    assert_eq!(0, running.library.songs().len());
    assert_eq!(2, running.library.count_for(SOURCE).unwrap());
    assert!(!running.library.is_watched(SOURCE));
    assert!(!SourcesDocument::load(&world.settings()).sources[0].enabled);
    world.write("Cher/Cher.txt", chart("Cher", "Believe"));
    a_while();

    running.library.set_enabled(SOURCE, true).unwrap();
    assert!(running.library.songs().len() >= 2);
    running.wait_for_titles(&["Waterloo", "Song 2", "Believe"]);
    assert!(!running.saw(|e| matches!(e, LibraryEvent::SourceReturned { .. } | LibraryEvent::SourceMissing { .. })));
}

#[test]
fn added_folder_is_scanned_followed_and_added_once() {
    let world = World::new();
    let running = world.start_with_two_songs();
    let more = world.dir.path().join("more");
    write(more.join("Cher.txt"), chart("Cher", "Believe"));
    let add = |folder: PathBuf| running.library.add_local_folder(&folder, |_| {}, &AtomicBool::new(false)).unwrap();

    add(more.clone());
    add(more.join(""));

    assert_eq!(["Waterloo", "Song 2", "Believe"], running.titles().as_slice());
    let sources = running.library.sources();
    assert_eq!((2, "more"), (sources.len(), sources[1].label.as_str()));
    assert_eq!(32, sources[1].id.len());
    assert_eq!(sources, SourcesDocument::load(&world.settings()).sources);
    write(more.join("Cher.txt"), chart("Cher", "Strong Enough"));
    running.wait_for_titles(&["Waterloo", "Song 2", "Strong Enough"]);

    running.library.remove_source(&sources[1].id).unwrap();
    assert_eq!(["Waterloo", "Song 2"], running.titles().as_slice());
    assert_eq!(1, running.library.sources().len());
    assert_eq!(0, running.library.count_for(&sources[1].id).unwrap());
}

#[test]
fn cancelled_rescan_changes_nothing() {
    let world = World::new();
    let running = world.start_with_two_songs();

    assert!(running.library.rescan(SOURCE, |_| {}, &AtomicBool::new(true)).is_err());

    assert_eq!(2, running.library.songs().len());
}

#[test]
fn usdb_songs_come_after_the_local_ones_and_can_be_switched_off() {
    let world = World::new();
    let running = world.start_with_two_songs();
    let entry =
        UsdbCatalogEntry { song_id: 7, artist: "Aqua".into(), title: "Barbie Girl".into(), ..UsdbCatalogEntry::default() };
    SqliteUsdbCatalog::new(open(&world.dir.path().join("library.db"))).upsert(&[entry]).unwrap();

    running.library.refresh_usdb().unwrap();
    assert_eq!(["Waterloo", "Song 2", "Barbie Girl"], running.titles().as_slice());
    assert_eq!(1, running.library.usdb_count());

    assert!(!running.library.is_available("usdb"));
    running.library.set_usdb_online(true);
    running.library.set_usdb_online(true);
    assert!(running.library.is_available("usdb"));
    assert_eq!(1, running.events.lock().unwrap().iter().filter(|e| **e == LibraryEvent::AvailabilityChanged).count());

    running.library.set_usdb_enabled(false).unwrap();
    assert_eq!((0, 2), (running.library.usdb_count(), running.library.songs().len()));
    assert!(SourcesDocument::load(&world.settings()).usdb_hidden);
}

#[test]
fn callback_may_call_and_even_drop_the_library() {
    let world = World::new();
    let shared: Arc<Mutex<Option<Library>>> = Arc::default();
    let (done, finished) = mpsc::channel();
    let in_callback = shared.clone();
    let library = world.open(Box::new(move |event| {
        // Single changes come on the library's own thread.
        if let LibraryEvent::ChartsChanged(_) = event {
            let library = in_callback.lock().unwrap().take().unwrap();
            scan(&library).unwrap();
            library.set_enabled(SOURCE, false).unwrap();
            drop(library);
            done.send(()).unwrap();
        }
    }));
    while library.songs().len() < 2 || !library.is_watched(SOURCE) {
        std::thread::sleep(Duration::from_millis(5));
    }
    *shared.lock().unwrap() = Some(library);

    world.write("Cher/Cher.txt", chart("Cher", "Believe"));

    finished.recv_timeout(Duration::from_secs(20)).expect("the callback hangs");
}

#[test]
fn callback_of_a_rescan_may_rescan() {
    let world = World::new();
    let running = world.start_with_two_songs();
    drop(running);
    let shared: Arc<Mutex<Option<Arc<Library>>>> = Arc::default();
    let in_callback = shared.clone();
    let library = Arc::new(world.open(Box::new(move |event| {
        let library = in_callback.lock().unwrap().clone();
        if let (LibraryEvent::Changed, Some(library)) = (event, library) {
            scan(&library).unwrap();
        }
    })));
    *shared.lock().unwrap() = Some(library.clone());
    let (done, finished) = mpsc::channel();

    // On another thread, so that a hang is a failure.
    fs::write(world.path("Blur/Blur.txt"), chart("Blur", "Parklife")).unwrap();
    let rescanning = library.clone();
    std::thread::spawn(move || done.send(scan(&rescanning).is_ok()));

    assert_eq!(Ok(true), finished.recv_timeout(Duration::from_secs(5)));
    *shared.lock().unwrap() = None;
}

#[test]
fn tips_and_labels() {
    let world = World::new();
    let running = world.start();

    assert_eq!("songs", running.library.source_label(SOURCE));
    assert_eq!("USDB", running.library.source_label("usdb"));
    assert_eq!("gone", running.library.source_label("gone"));
    let local = Song { source_id: SOURCE.into(), ..Song::default() };
    assert_eq!("songs is not connected — plug in the drive.", running.library.unavailable_tip(&local));
    let usdb = Song { usdb_id: Some(1), ..Song::default() };
    assert_eq!("Offline — USDB songs need the internet", running.library.unavailable_tip(&usdb));
}
