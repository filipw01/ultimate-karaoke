//! English and Polish (`languages/`), built into the app together with those of the editor, of the DJ's panels and of the Creator's
//! (`packages/*/languages`). The page gets the whole table of its language; the crates below (song checks, drive messages)
//! look texts up here.

use std::collections::HashMap;
use std::path::Path;

use serde::Serialize;
use specta::Type;
use uk_core::localization::{TextTable, text};

macro_rules! language {
    ($code:literal, $name:literal) => {
        (
            $code,
            $name,
            [
                include_str!(concat!("../../../../languages/", $code, ".json")),
                include_str!(concat!("../../../../packages/editor/languages/", $code, ".json")),
                include_str!(concat!("../../../../packages/dj-panels/languages/", $code, ".json")),
                include_str!(concat!("../../../../packages/creator-panels/languages/", $code, ".json")),
            ],
        )
    };
}

/// Code, the language's own name, and its files: the app's, the editor's, the DJ's panels', the Creator's. English first.
const LANGUAGES: [(&str, &str, [&str; 4]); 2] = [language!("en", "English"), language!("pl", "Polski")];

#[derive(Debug, Clone, Serialize, Type)]
pub struct Language {
    pub code: String,
    pub name: String,
}

pub fn languages() -> Vec<Language> {
    LANGUAGES.iter().map(|(code, name, _)| Language { code: (*code).into(), name: (*name).into() }).collect()
}

/// Every text in one language; a text without translation is there in English.
#[derive(Debug, Clone, Serialize, Type)]
pub struct Texts {
    pub language: String,
    pub texts: HashMap<String, String>,
}

/// The language to use: the chosen one, or English where the app no longer has it; before a choice the system's ("pl-PL" is
/// "pl"), else English.
pub fn pick(chosen: Option<&str>, system: &str) -> &'static str {
    let known = |code: &str| LANGUAGES.iter().map(|(c, ..)| *c).find(|c| *c == code);
    let of_system = || system.split(['-', '_', '.']).next().unwrap_or_default().to_lowercase();
    chosen.map_or_else(|| known(&of_system()), known).unwrap_or("en")
}

pub fn table(language: &str) -> Texts {
    let english = read("en");
    let table = TextTable::new(english.clone(), Some(read(language)));
    Texts { language: language.into(), texts: english.into_keys().map(|key| (key.clone(), table.get(&key))).collect() }
}

/// The guests' phones read their texts from a folder: `<code>.json`, as in `languages/`.
pub fn write_for_phones(folder: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    LANGUAGES.iter().try_for_each(|(code, _, [of_the_app, ..])| std::fs::write(folder.join(format!("{code}.json")), of_the_app))
}

/// From now on the crates below the interface speak this language.
pub fn speak(texts: &Texts) {
    let texts = texts.texts.clone();
    text::set_lookup(move |key| texts.get(key).cloned());
}

fn read(language: &str) -> HashMap<String, String> {
    let files = LANGUAGES.iter().find(|(code, ..)| *code == language).map(|(_, _, files)| files);
    let parsed = |json: &&str| serde_json::from_str::<HashMap<String, String>>(json).expect("the tests check the files");
    let mut texts: HashMap<_, _> = files.into_iter().flatten().flat_map(parsed).collect();
    // The shared panels still use the former names. Keep their source dictionaries identical.
    for (old, new) in [
        ("room.service", "tv.phone_service"),
        ("room.port", "tv.phone_port"),
        ("queue.requested_songbook", "tv.requested"),
        ("queue.requested_before_restart", "tv.before_restart"),
        ("session.none_open", "tv.history"),
        ("panel.Songbook", "settings.page.phones"),
        ("single.back_to_dj", "tv.back"),
        ("single.tip_back", "tv.back"),
        ("game_player.requested_songbook", "tv.requested"),
    ] {
        if let Some(value) = texts.get(new).cloned() {
            texts.insert(old.into(), value);
        }
    }
    texts
}

#[cfg(test)]
mod tests {
    use uk_core::localization::placeholders_match;

    use super::*;

    #[test]
    fn the_chosen_language_then_the_systems_then_english() {
        assert_eq!(pick(Some("en"), "pl-PL"), "en");
        assert_eq!(pick(None, "pl-PL"), "pl");
        assert_eq!(pick(None, "pl_PL.UTF-8"), "pl");
        assert_eq!(pick(None, "nl"), "en");
        assert_eq!(pick(Some("de"), "pl-PL"), "en", "chosen when the app had more languages");
    }

    #[test]
    fn a_missing_translation_shows_in_english() {
        let polish = table("pl").texts;
        assert_eq!(polish["theme.Dark"], "Ciemny");
        assert!(table("en").texts.keys().all(|key| polish.contains_key(key)));
    }

    /// What Ultrastar DJ's own test asks of its files.
    #[test]
    fn translations_have_known_keys_and_the_same_placeholders() {
        let english = read("en");
        for (code, ..) in LANGUAGES {
            for (key, translated) in read(code) {
                let original = english.get(&key).unwrap_or_else(|| panic!("{code}: {key} is not in en.json"));
                assert!(placeholders_match(original, &translated), "{code}: {key}");
            }
        }
    }

    #[test]
    fn one_key_never_means_two_texts() {
        let [app, editor, panels, creator] =
            LANGUAGES[0].2.map(|json| serde_json::from_str::<HashMap<String, String>>(json).unwrap());
        // The sofa settings reuse editor tool names. Identical keys must agree in both languages.
        for (_, _, files) in LANGUAGES {
            let mut merged = HashMap::new();
            for json in files {
                for (key, value) in serde_json::from_str::<HashMap<String, String>>(json).unwrap() {
                    if let Some(previous) = merged.insert(key.clone(), value.clone()) {
                        assert_eq!(previous, value, "{key}");
                    }
                }
            }
        }
        assert!(!creator.keys().any(|key| app.contains_key(key) || panels.contains_key(key) || editor.contains_key(key)));
        // The panels of Ultrastar DJ use texts the app has as well
        assert!(panels.iter().all(|(key, text)| app.get(key).is_none_or(|of_the_app| of_the_app == text)));
    }

    #[test]
    fn every_text_is_there_in_polish() {
        let polish = read("pl");
        let missing: Vec<_> = read("en").into_keys().filter(|key| polish.get(key).is_none_or(|t| t.trim().is_empty())).collect();
        assert!(missing.is_empty(), "{missing:?}");
    }
}
