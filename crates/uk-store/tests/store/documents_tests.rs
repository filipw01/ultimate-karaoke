//! Not from C#: each settings document as Ultrastar DJ writes it is read, and written the same way.

use std::fmt::Debug;

use serde_json::{Value, json};
use uk_core::game::Difficulty;
use uk_core::players::{MicColor, MicMark, PlayerConfig};
use uk_core::queue::SavedParty;
use uk_core::settings::SettingsStore;
use uk_core::songs::{SongMark, SongSource, UsdbTextsMode};
use uk_core::window_placement::WindowPlacement;
use uk_store::JsonSettingsStore;
use uk_store::documents::{
    AppDocument, ChannelOutput, Document, LibraryColumn, MarksDocument, NoteBarStyle, OutputsDocument, PlayersDocument,
    SongbookDocument, SourcesDocument, UsdbDocument, UsdbTextsDocument, new_pin,
};

use crate::{temp_dir, write};

#[track_caller]
fn assert_document<T: Document + PartialEq + Debug>(name: &str, json: Value, document: T) {
    let dir = temp_dir();
    let store = JsonSettingsStore::new(dir.path());
    write(dir.path().join(format!("{name}.json")), json.to_string());
    assert_eq!(document, T::load(&store));

    document.save(&store).unwrap();
    assert_eq!(json, store.load(name, Value::Null));
}

#[test]
fn app() {
    assert_document(
        "app",
        json!({
            "lightTheme": true, "lyricsOffsetMs": -20.5, "nowPlayingHidden": true, "hideTooltips": true,
            "noteBarStyle": "Black", "hideGridLines": true, "reduceEffects": true, "nowPlayingX": 10.5, "nowPlayingY": 20.0,
            "visibleColumns": ["Artist", "Bpm"], "showTagsColumn": true, "hidePlaysColumn": true, "showRatingsColumn": true,
            "showLikedColumn": true, "showAccuracyColumn": true, "ratingColumnsShown": true, "disableBackgroundMusic": true,
            "showBrokenSongs": true, "hideBlacklistedSongs": true,
            "mainWindow": { "x": 1, "y": 2, "width": 3.0, "height": 4.0, "mode": "Normal", "screenX": 0, "screenY": 0 },
            "language": "pl",
        }),
        AppDocument {
            light_theme: true,
            lyrics_offset_ms: -20.5,
            now_playing_hidden: true,
            hide_tooltips: true,
            note_bar_style: NoteBarStyle::Black,
            hide_grid_lines: true,
            reduce_effects: true,
            now_playing_x: Some(10.5),
            now_playing_y: Some(20.0),
            visible_columns: Some(vec![LibraryColumn::Artist, LibraryColumn::Bpm]),
            show_tags_column: true,
            hide_plays_column: true,
            show_ratings_column: true,
            show_liked_column: true,
            show_accuracy_column: true,
            rating_columns_shown: true,
            disable_background_music: true,
            show_broken_songs: true,
            hide_blacklisted_songs: true,
            main_window: Some(WindowPlacement { x: 1, y: 2, width: 3.0, height: 4.0, ..WindowPlacement::default() }),
            language: Some("pl".into()),
        },
    );
}

#[test]
fn the_columns_ultrastar_dj_may_not_know_are_kept_apart() {
    use LibraryColumn::{Accuracy, Artist, Bpm, Liked, Plays, Ratings, Tags};
    let mut app = AppDocument::default();
    assert_eq!([&LibraryColumn::DEFAULT_VISIBLE[..], &[Plays]].concat(), app.columns(), "Plays shows by default");
    app.set_columns(&[Accuracy, Liked, Ratings, Tags, Bpm, Artist]);
    assert_eq!(Some(vec![Artist, Bpm]), app.visible_columns);
    assert_eq!(vec![Artist, Tags, Bpm, Ratings, Liked, Accuracy], app.columns());
    app.set_columns(&[]);
    assert!(app.columns().is_empty());
}

/// They were off at first and nobody knew of them (owner, 2026-12-22).
#[test]
fn the_rating_columns_show_once_in_a_document_that_never_chose_them() {
    use LibraryColumn::{Accuracy, Liked, Plays, Ratings};
    let dir = temp_dir();
    let store = JsonSettingsStore::new(dir.path());
    let is_there = |app: &AppDocument| [Plays, Ratings, Liked, Accuracy].map(|column| app.columns().contains(&column));
    let all = [true; 4];
    assert_eq!(all, is_there(&AppDocument::load(&store)), "a first start");

    let off = json!({ "showRatingsColumn": false, "showLikedColumn": false, "showAccuracyColumn": false });
    write(dir.path().join("app.json"), off.to_string());
    let mut app = AppDocument::load(&store);
    assert_eq!(all, is_there(&app), "as the owner's document");
    app.set_columns(&[Plays]);
    app.save(&store).unwrap();
    assert_eq!([true, false, false, false], is_there(&AppDocument::load(&store)), "hidden by hand they stay hidden");

    write(dir.path().join("app.json"), json!({ "showLikedColumn": true }).to_string());
    assert_eq!([true, false, true, false], is_there(&AppDocument::load(&store)), "one was chosen: as it was");
}

#[test]
fn app_of_an_older_version_is_not_a_first_start() {
    let old: AppDocument = serde_json::from_value(json!({ "lightTheme": true, "difficulty": "Medium" })).unwrap();

    assert_eq!(AppDocument { light_theme: true, ..AppDocument::default() }, old);
    assert_eq!((NoteBarStyle::White, false), (old.note_bar_style, old.show_broken_songs));
}

#[test]
fn app_at_a_first_start() {
    let app = AppDocument::first_start();

    assert_eq!((true, NoteBarStyle::Black), (app.light_theme, app.note_bar_style));
    assert_eq!((true, true, None), (app.show_broken_songs, app.now_playing_hidden, app.language));
}

#[test]
fn outputs() {
    assert_document(
        "outputs",
        json!({
            "game": { "mpvDeviceId": "pipewire/tv", "deviceChannels": 8, "channelOffset": 2, "gain": 0.5, "name": "LG TV" },
            "preview": { "mpvDeviceId": "auto", "deviceChannels": 2, "channelOffset": 0, "gain": 0.8 },
            "latencyMs": { "pipewire/tv|2": 120.5 },
        }),
        OutputsDocument {
            game: ChannelOutput {
                mpv_device_id: "pipewire/tv".into(),
                device_channels: 8,
                channel_offset: 2,
                gain: 0.5,
                name: Some("LG TV".into()),
            },
            preview: ChannelOutput::default(),
            latency_ms: [("pipewire/tv|2".to_owned(), 120.5)].into(),
        },
    );
}

#[test]
fn old_lyrics_offset_becomes_the_latency_once() {
    let mut app = AppDocument { lyrics_offset_ms: -150.0, ..AppDocument::default() };
    let mut outputs = OutputsDocument::default();
    let key = outputs.game.key();

    assert!(outputs.adopt_lyrics_offset(&mut app, &key));
    assert_eq!(Some(&150.0), outputs.latency_ms.get("auto|0"));
    assert_eq!(0.0, app.lyrics_offset_ms);
    assert!(!outputs.adopt_lyrics_offset(&mut app, &key));

    // Latencies measured since then win.
    app.lyrics_offset_ms = 70.0;
    assert!(!outputs.adopt_lyrics_offset(&mut app, &key));
    assert_eq!(Some(&150.0), outputs.latency_ms.get("auto|0"));
}

#[test]
fn sources() {
    assert_document(
        "sources",
        json!({
            "sources": [{ "id": "abc", "type": "LocalFolder", "label": "Songs", "path": "/music/Songs", "enabled": false }],
            "usdbHidden": true,
        }),
        SourcesDocument {
            sources: vec![SongSource { enabled: false, ..SongSource::local_folder("abc", "/music/Songs") }],
            usdb_hidden: true,
        },
    );
}

#[test]
fn songbook() {
    assert_document(
        "songbook",
        json!({
            "port": 5000, "pinEnabled": true, "pin": "0042", "autoStart": true, "requestsClosed": true,
        }),
        SongbookDocument { port: 5000, pin_enabled: true, pin: "0042".into(), auto_start: true, requests_closed: true },
    );

    let first = SongbookDocument::first_start();
    assert_eq!((4747, false, true), (first.port, first.pin_enabled, first.auto_start));
}

#[test]
fn pin_is_four_digits() {
    for _ in 0..100 {
        let pin = new_pin();
        assert!(pin.len() == 4 && pin.bytes().all(|digit| digit.is_ascii_digit()), "{pin}");
    }
}

#[test]
fn usdb() {
    let document = UsdbDocument { username: Some("dj".into()), password: Some("secret".into()), full_sync_done: true };
    assert!(!format!("{document:?}").contains("secret"));
    assert_document("usdb", json!({ "username": "dj", "password": "secret", "fullSyncDone": true }), document);
    assert_document("usdb", json!({ "fullSyncDone": false }), UsdbDocument::default());
}

#[test]
fn usdb_texts() {
    assert_document(
        "usdb-texts",
        json!({ "mode": "Favourites", "folder": "/texts", "paused": true }),
        UsdbTextsDocument { mode: UsdbTextsMode::Favourites, folder: Some("/texts".into()), paused: true },
    );
}

#[test]
fn marks() {
    assert_document(
        "marks",
        json!({
            "marks": [{
                "songId": "s::a", "artist": "A", "title": "T", "favourite": true, "broken": false, "note": "low",
                "blacklisted": false,
            }],
        }),
        MarksDocument {
            marks: vec![SongMark {
                song_id: "s::a".into(),
                artist: "A".into(),
                title: "T".into(),
                favourite: true,
                note: Some("low".into()),
                ..SongMark::default()
            }],
        },
    );
}

#[test]
fn party() {
    assert_document("party", json!({ "queue": [], "requests": [] }), SavedParty::default());
}

#[test]
fn players_are_always_four() {
    let dir = temp_dir();
    let store = JsonSettingsStore::new(dir.path());
    assert_eq!(vec![1, 2, 3, 4], PlayersDocument::load(&store).players.iter().map(|p| p.id).collect::<Vec<_>>());

    PlayersDocument { players: vec![PlayerConfig::new(1)] }.save(&store).unwrap();
    assert_eq!(PlayersDocument::first_start(), PlayersDocument::load(&store));
}

/// Not from C#: as written before the microphones had a name, a colour of their own and a mark (D22).
#[test]
fn players_written_before_the_microphones_had_names_load_unchanged() {
    let slot = |id: i32, color: &str| {
        json!({
            "id": id, "active": id <= 2, "color": color, "inputGain": 1.0, "threshold": 0.02, "mixGain": 1.0,
            "mixBoost": 1.0, "mixMuted": false, "calibrations": {},
        })
    };
    let mut players = vec![slot(1, "blue"), slot(2, "red"), slot(3, "green"), slot(4, "yellow")];
    players[0]["singerName"] = json!("Anna");
    players[0]["mic"] = json!({ "deviceId": "SingStar", "channel": "Left" });
    players[1]["difficulty"] = json!("Hard");
    players[1]["calibrations"] = json!({ "tv|0": 210.0 });
    let old = json!({ "players": players });
    let dir = temp_dir();
    let store = JsonSettingsStore::new(dir.path());
    write(dir.path().join("players.json"), old.to_string());

    let document = PlayersDocument::load(&store);

    assert_eq!(vec![1, 2, 3, 4], document.players.iter().map(|p| p.id).collect::<Vec<_>>());
    assert!(document.players.iter().all(|p| p.mic_name.is_none() && p.mark == MicMark::Plain));
    let colors: Vec<MicColor> = document.players.iter().map(PlayerConfig::mic_color).collect();
    assert_eq!(vec![MicColor::Blue, MicColor::Red, MicColor::Green, MicColor::Yellow], colors);
    assert_eq!(
        (Some("Anna"), "Microphone 1", Some(Difficulty::Hard), Some(210.0)),
        (
            document.players[0].singer_name.as_deref(),
            document.players[0].mic_label().as_str(),
            document.players[1].difficulty,
            document.players[1].calibration_for("tv|0")
        )
    );
    document.save(&store).unwrap();
    assert_eq!(old, store.load("players", Value::Null), "written back as it was");
}

/// From when there was one for everybody: nobody's changes silently.
#[test]
fn the_old_difficulty_of_all_goes_to_the_players_without_one() {
    let dir = temp_dir();
    let store = JsonSettingsStore::new(dir.path());
    let mut document = PlayersDocument::first_start();
    document.players[1].difficulty = Some(Difficulty::Hard);
    document.save(&store).unwrap();
    write(dir.path().join("app.json"), r#"{"difficulty":"Medium"}"#);
    let levels = |document: &PlayersDocument| document.players.iter().map(PlayerConfig::difficulty).collect::<Vec<_>>();
    let expected = [Difficulty::Medium, Difficulty::Hard, Difficulty::Medium, Difficulty::Medium];

    assert_eq!(expected, levels(&PlayersDocument::load(&store))[..]);

    write(dir.path().join("app.json"), r#"{"difficulty":"Hard"}"#);
    assert_eq!(expected, levels(&PlayersDocument::load(&store))[..], "once, and it is saved");
}

#[test]
fn an_old_difficulty_of_all_that_is_the_default_or_unknown_changes_nothing() {
    for app in [r#"{"difficulty":"Easy"}"#, r#"{"difficulty":"Insane"}"#, "{}"] {
        let dir = temp_dir();
        write(dir.path().join("app.json"), app);
        assert_eq!(PlayersDocument::first_start(), PlayersDocument::load(&JsonSettingsStore::new(dir.path())), "{app}");
        assert!(!dir.path().join("players.json").exists());
    }
}

#[test]
fn old_calibration_is_moved_to_its_output_and_saved() {
    let dir = temp_dir();
    let store = JsonSettingsStore::new(dir.path());
    let mut document = PlayersDocument::first_start();
    document.players[1].calibrated_total_ms = Some(210.0);
    document.players[1].calibration_output_key = Some("tv|0".into());
    document.save(&store).unwrap();

    let migrated = PlayersDocument::load(&store);

    assert_eq!(Some(210.0), migrated.players[1].calibration_for("tv|0"));
    let stored = store.load("players", Value::Null);
    assert_eq!(json!({ "tv|0": 210.0 }), stored["players"][1]["calibrations"]);
    assert_eq!(None, stored["players"][1].get("calibratedTotalMs"));
}

/// Not from C#.
#[test]
fn the_singers_screens_get_their_settings() {
    let app = AppDocument { note_bar_style: NoteBarStyle::White, hide_grid_lines: true, ..AppDocument::default() };

    let screens = app.screen_settings();

    assert_eq!(NoteBarStyle::White, screens.note_bar_style);
    assert_eq!((true, false), (screens.hide_grid_lines, screens.reduce_effects));
}

#[test]
fn evening_restores_the_last_duet_and_reads_the_old_list_of_names() {
    use uk_core::players::{EveningSingers, NextSinger, Who};
    let dir = temp_dir();
    let store = JsonSettingsStore::new(dir.path());
    write(dir.path().join("evening.json"), r#"[{"name":"Ania","clientId":"phone"},{"name":"Jan"}]"#);
    let mut evening = EveningSingers::load(&store);
    assert!(evening.default_singers(2).is_empty());
    let duet = [
        NextSinger { who: Who::Name("Jan".into()), voice: Some(1) },
        NextSinger { who: Who::Name("Ania".into()), voice: Some(0) },
    ];
    evening.remember_sung(&duet);
    let solo = evening.default_singers(1);
    assert_eq!(solo.len(), 2);
    assert!(solo.iter().all(|s| s.voice.is_none()));
    evening.remember_sung(&solo);
    evening.save(&store).unwrap();
    let restored = EveningSingers::load(&JsonSettingsStore::new(dir.path()));
    assert_eq!(restored.of_phone_own("phone").unwrap().name, "Ania");
    assert_eq!(restored.default_singers(2), duet);
    assert_eq!(restored.default_singers(1)[0].who, duet[0].who);
}

#[test]
fn retired_window_and_announcement_mic_do_not_change_live_settings() {
    let dir = temp_dir();
    let store = JsonSettingsStore::new(dir.path());
    store.save("app", &json!({"language":"pl","djWindow":{"x":10,"y":20,"width":555.0,"height":444.0,"mode":"Normal","screenX":0,"screenY":0}})).unwrap();
    store.save("dj-mic", &json!({"mic":{"deviceId":"old","channel":"Left"},"volume":0.8})).unwrap();
    let app = AppDocument::load(&store);
    assert_eq!(Some("pl"), app.language.as_deref());
    assert!(app.main_window.is_none());
    assert_eq!(PlayersDocument::first_start(), PlayersDocument::load(&store));
    app.save(&store).unwrap();
    assert!(store.load("app", Value::Null).get("djWindow").is_none());
}
