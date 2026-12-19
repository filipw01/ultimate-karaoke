//! Not from C#: the owner's songs (read only) in `$ULTRASTAR_SONGS`, with times. Skipped without it. The database is in a
//! temporary folder.
//!
//! `ULTRASTAR_SONGS=… cargo test --release -p uk-store real_library -- --nocapture`

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use uk_core::songs::ultrastar_parser::parse_song;
use uk_core::songs::{Song, SongSource, validate};
use uk_store::documents::{Document, SourcesDocument};
use uk_store::{
    DiskFiles, JsonSettingsStore, Library, LibraryEvent, LibraryTiming, SqliteSongRepository, SqliteUsdbCatalog, read_chart,
};

use crate::{open, temp_dir};

fn start(data: &Path, on_event: mpsc::Sender<LibraryEvent>) -> Library {
    let database = open(&data.join("library.db"));
    let usdb = Arc::new(SqliteUsdbCatalog::new(database.clone()));
    let on_event = Box::new(move |event| drop(on_event.send(event)));
    let repository = SqliteSongRepository::new(database);
    Library::open(JsonSettingsStore::new(data), repository, usdb, LibraryTiming::default(), on_event).unwrap()
}

#[test]
fn second_start_reads_the_library_without_a_scan() {
    let Some(folder) = std::env::var_os("ULTRASTAR_SONGS") else { return };
    let dir = temp_dir();
    let sources = vec![SongSource::local_folder("owner", folder.to_string_lossy())];
    SourcesDocument { sources, usdb_hidden: false }.save(&JsonSettingsStore::new(dir.path())).unwrap();

    let (sender, events) = mpsc::channel();
    let started = Instant::now();
    let library = start(dir.path(), sender);
    while events.recv_timeout(Duration::from_secs(300)).unwrap() != LibraryEvent::Changed {}
    println!("First start, watched and scanned: {:?}, {} songs", started.elapsed(), library.songs().len());
    let first = library.songs();
    assert!(!first.is_empty());
    drop(library);

    let (sender, events) = mpsc::channel();
    let started = Instant::now();
    let library = start(dir.path(), sender);
    println!("Second start, songs there: {:?}", started.elapsed());
    assert_eq!(first, library.songs());
    while !library.is_watched("owner") {
        std::thread::sleep(Duration::from_millis(1));
    }
    println!("Second start, watching: {:?}", started.elapsed());
    assert_eq!(Vec::<LibraryEvent>::new(), events.try_iter().collect::<Vec<_>>());

    let started = Instant::now();
    library.rescan("owner", |_| {}, &AtomicBool::new(false)).unwrap();
    println!("Rescan without changes: {:?}", started.elapsed());
    assert_eq!(first, library.songs());
    let sessions = first.iter().filter(|song| song.creator_session.is_some()).count();
    println!("Songs with a Creator session: {sessions}");
    own_sound(&first);
}

/// How many songs play with the sound file their chart names, and which of them only because the case does not count.
fn own_sound(songs: &[Song]) {
    let checked: Vec<_> = songs.iter().map(|song| (song, validate(song, &DiskFiles))).collect();
    let playing = checked.iter().filter(|(_, check)| check.is_valid() && check.song.audio_path.is_some()).count();
    println!("Songs with a sound file of their own: {playing} of {}", songs.len());
    for (song, check) in &checked {
        let chart = song.txt_path.as_deref().unwrap();
        let named = parse_song(chart, &song.source_id, &read_chart(Path::new(chart)).unwrap()).unwrap();
        if song.is_duet {
            let parts = [song.voice_name(0), song.voice_name(1)];
            assert_eq!(parts, [named.voice_name(0), named.voice_name(1)], "{}", song.title);
            println!("Duet {}: {parts:?}", song.title);
        }
        if named.audio_path != song.audio_path {
            println!("In another case: valid {}, {:?}", check.is_valid(), check.song.audio_path);
        }
    }
}
