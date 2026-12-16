//! Not from C#: Ultrastar DJ has no tests of its `JsonSettingsStore`.

use std::fs;

use serde_json::json;
use uk_core::settings::SettingsStore;
use uk_store::JsonSettingsStore;

use crate::{temp_dir, write};

#[test]
fn missing_document_is_the_defaults() {
    let dir = temp_dir();
    assert_eq!(7, JsonSettingsStore::new(dir.path()).load("app", 7));
}

#[test]
fn saved_document_is_indented_and_leaves_no_temporary_file() {
    let dir = temp_dir();
    let store = JsonSettingsStore::new(dir.path());
    store.save("app", &json!({ "old": true })).unwrap();

    store.save("app", &json!({ "lightTheme": true })).unwrap();

    assert_eq!("{\n  \"lightTheme\": true\n}", fs::read_to_string(dir.path().join("app.json")).unwrap());
    assert_eq!(json!({ "lightTheme": true }), store.load("app", json!(null)));
    assert_eq!(1, fs::read_dir(dir.path()).unwrap().count());
}

#[test]
fn damaged_document_is_the_defaults() {
    let dir = temp_dir();
    let store = JsonSettingsStore::new(dir.path());
    for damaged in ["", "{\"a\":", "[1]", "null", "\0\0\0\0"] {
        write(dir.path().join("app.json"), damaged);
        assert_eq!(7, store.load("app", 7), "{damaged:?}");
    }
}

#[test]
fn byte_order_mark_is_skipped() {
    let dir = temp_dir();
    write(dir.path().join("app.json"), b"\xef\xbb\xbf7");
    assert_eq!(7, JsonSettingsStore::new(dir.path()).load("app", 0));
}

#[test]
fn failed_save_is_an_error_and_keeps_the_old_document() {
    let dir = temp_dir();
    let store = JsonSettingsStore::new(dir.path());
    store.save("app", &1).unwrap();
    // Something in the way of the temporary file.
    fs::create_dir(dir.path().join("app.json.tmp")).unwrap();

    assert!(store.save("app", &2).is_err());
    assert_eq!(1, store.load("app", 0));
}

#[cfg(unix)]
#[test]
fn only_the_user_can_read_the_documents() {
    use std::os::unix::fs::PermissionsExt;
    let dir = temp_dir();
    JsonSettingsStore::new(dir.path()).save("usdb", &json!({ "password": "secret" })).unwrap();

    assert_eq!(0o600, fs::metadata(dir.path().join("usdb.json")).unwrap().permissions().mode() & 0o777);
}
