//! Not from C#.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use uk_core::game::Difficulty;
use uk_core::settings::SettingsStore;
use uk_store::documents::{Document, PlayersDocument, SongbookDocument, SourcesDocument, UsdbDocument};
use uk_store::{DjImport, JsonSettingsStore, import_ultrastar_dj};

use crate::{temp_dir, write};

fn ultrastar_dj(folder: &Path) -> PathBuf {
    let data = folder.join("UltrastarDJ");
    write(data.join("library.db"), "songs");
    write(
        data.join("settings/sources.json"),
        r#"{"sources":[{"id":"abc","type":"LocalFolder","label":"Songs","path":"/music/Songs","enabled":true,"later":1}],"usdbHidden":false,"never":null}"#,
    );
    write(data.join("settings/usdb.json"), r#"{"username":"dj","password":"secret","fullSyncDone":true}"#);
    write(data.join("settings/marks.json"), "{ half written");
    write(data.join("settings/players.json"), r#"{"players":[]}"#);
    write(data.join("settings/unknown.json"), "{}");
    write(data.join("settings/dj-mic.json"), r#"{"volume":0.8}"#);
    data
}

/// Every file below a folder with its content and time.
fn contents(folder: &Path) -> BTreeMap<PathBuf, (Vec<u8>, SystemTime)> {
    let files = walkdir::WalkDir::new(folder).into_iter().map(Result::unwrap).filter(|entry| entry.file_type().is_file());
    files.map(|f| (f.path().to_owned(), (fs::read(f.path()).unwrap(), f.metadata().unwrap().modified().unwrap()))).collect()
}

#[test]
fn documents_are_copied_and_ultrastar_djs_stay_as_they_are() {
    let dir = temp_dir();
    let data = ultrastar_dj(dir.path());
    let before = contents(&data);
    let settings = dir.path().join("UltimateKaraoke/settings");
    write(settings.join("players.json"), r#"{"players":["mine"]}"#);

    let import = import_ultrastar_dj(&data, &settings).unwrap();

    let expected = DjImport {
        imported: vec!["sources", "usdb"],
        kept: vec!["players"],
        unreadable: vec!["marks"],
        changed: vec!["usdb.fullSyncDone".into()],
        unknown: vec!["sources.sources[0].later".into(), "dj-mic".into()],
    };
    assert_eq!(expected, import);
    assert_eq!(before, contents(&data));
    let store = JsonSettingsStore::new(&settings);
    assert_eq!("abc", SourcesDocument::load(&store).sources[0].id);
    assert_eq!(serde_json::json!({ "players": ["mine"] }), store.load("players", serde_json::Value::Null));
    // The catalog stays behind, so all of it has to be synced again.
    let usdb = UsdbDocument::load(&store);
    assert_eq!((Some("secret"), false), (usdb.password.as_deref(), usdb.full_sync_done));
    let mut files: Vec<_> = fs::read_dir(&settings).unwrap().map(|entry| entry.unwrap().file_name()).collect();
    files.sort();
    assert_eq!(vec!["players.json", "sources.json", "usdb.json"], files);
}

#[test]
fn its_songbook_keeps_port_and_pin_but_starts_with_the_app_and_has_no_public_link() {
    let dir = temp_dir();
    let (data, settings) = (dir.path().join("UltrastarDJ"), dir.path().join("settings"));
    write(
        data.join("settings/songbook.json"),
        r#"{"port":5000,"pinEnabled":true,"pin":"0042","autoStart":false,"requestsClosed":false,"publicLink":true}"#,
    );

    let import = import_ultrastar_dj(&data, &settings).unwrap();

    let songbook = SongbookDocument::load(&JsonSettingsStore::new(&settings));
    assert_eq!((5000, true, "0042"), (songbook.port, songbook.pin_enabled, songbook.pin.as_str()));
    assert!(songbook.auto_start);
    assert_eq!(["songbook.autoStart"], import.changed[..]);
    assert_eq!(["songbook.publicLink"], import.unknown[..], "told once, and it stays behind");
    assert!(!fs::read_to_string(settings.join("songbook.json")).unwrap().contains("publicLink"));
}

/// Everything is in one window here (D18).
#[test]
fn its_displays_stay_behind() {
    let dir = temp_dir();
    let (data, settings) = (dir.path().join("UltrastarDJ"), dir.path().join("settings"));
    write(data.join("settings/displays.json"), r#"{"beamer1":{"id":"Beamer1","playerIds":[1,2]},"singleScreen":"Off"}"#);

    let import = import_ultrastar_dj(&data, &settings).unwrap();

    assert_eq!(DjImport { unknown: vec!["displays".into()], ..DjImport::default() }, import);
    assert!(!settings.join("displays.json").exists());
}

#[test]
fn its_difficulty_of_all_goes_to_the_players_without_one() {
    let levels = |players: Option<&str>| {
        let dir = temp_dir();
        let (data, settings) = (dir.path().join("UltrastarDJ"), dir.path().join("settings"));
        write(data.join("settings/app.json"), r#"{"lightTheme":true,"difficulty":"Hard"}"#);
        if let Some(players) = players {
            write(data.join("settings/players.json"), players);
        }
        let import = import_ultrastar_dj(&data, &settings).unwrap();
        assert_eq!((vec!["app.difficulty".to_owned()], Vec::<String>::new()), (import.changed, import.unknown));
        let players = PlayersDocument::load(&JsonSettingsStore::new(&settings)).players;
        players.iter().map(|player| player.difficulty).collect::<Vec<_>>()
    };
    let players = r#"{"players":[{"id":1,"color":"blue"},{"id":2,"color":"red","difficulty":"Medium"},
        {"id":3,"color":"green"},{"id":4,"color":"yellow"}]}"#;

    let (hard, medium) = (Some(Difficulty::Hard), Some(Difficulty::Medium));
    assert_eq!(vec![hard, medium, hard, hard], levels(Some(players)));
    assert_eq!(vec![hard; 4], levels(None), "Ultrastar DJ never saved its players");
}

#[test]
fn without_ultrastar_dj_nothing_happens() {
    let dir = temp_dir();

    let import = import_ultrastar_dj(&dir.path().join("UltrastarDJ"), &dir.path().join("settings")).unwrap();

    assert_eq!(DjImport::default(), import);
}
