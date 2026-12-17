//! Not from C#.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use uk_core::settings::SettingsStore;
use uk_store::documents::{Document, SourcesDocument, UsdbDocument};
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
        unknown: vec!["sources.sources[0].later".into()],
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
fn without_ultrastar_dj_nothing_happens() {
    let dir = temp_dir();

    let import = import_ultrastar_dj(&dir.path().join("UltrastarDJ"), &dir.path().join("settings")).unwrap();

    assert_eq!(DjImport::default(), import);
}
