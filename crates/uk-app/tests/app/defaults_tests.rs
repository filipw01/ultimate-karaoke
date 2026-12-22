use serde_json::{Value, json};
use uk_app::stage::GameDefaults;
use uk_store::JsonSettingsStore;
use uk_store::documents::Document;

/// What is stored, loaded by the app.
fn loaded(stored: Value) -> (GameDefaults, JsonSettingsStore, tempfile::TempDir) {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("game-defaults.json"), stored.to_string()).unwrap();
    let store = JsonSettingsStore::new(folder.path());
    (GameDefaults::load(&store), store, folder)
}

#[test]
fn the_music_between_songs_is_heard_as_background_beside_them() {
    // mpv's scale is cubic.
    let below_db = -60.0 * GameDefaults::default().between.log10();
    assert!((6.0..=8.0).contains(&below_db), "{below_db}");
}

#[test]
fn the_old_default_of_the_music_between_songs_is_raised_once() {
    let (defaults, store, _folder) = loaded(json!({ "music": 0.6, "between": 0.5 }));
    assert_eq!((defaults.between, defaults.music), (0.75, 0.6));

    // Chosen by somebody after that.
    GameDefaults { between: 0.5, ..defaults }.save(&store).unwrap();
    assert_eq!(GameDefaults::load(&store).between, 0.5);
}

#[test]
fn a_chosen_volume_of_the_music_between_songs_stays() {
    for chosen in [0.0, 0.3, 1.0] {
        assert_eq!(loaded(json!({ "between": chosen })).0.between, chosen);
    }
    assert_eq!(loaded(json!({ "music": 0.6 })).0.between, 0.75);
}
