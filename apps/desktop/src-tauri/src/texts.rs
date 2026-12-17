//! The 13 language files (`languages/`), built into the app together with the editor's own (`packages/editor/languages`). The page gets the whole table of its language; the crates
//! below (song checks, drive messages) look texts up here.

use std::collections::HashMap;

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
            ],
        )
    };
}

/// Code, the language's own name, and its files: the app's and the editor's. English first, then as in Ultrastar DJ.
const LANGUAGES: [(&str, &str, [&str; 2]); 13] = [
    language!("en", "English"),
    language!("de", "Deutsch"),
    language!("fr", "Français"),
    language!("it", "Italiano"),
    language!("es", "Español"),
    language!("pt", "Português"),
    language!("pl", "Polski"),
    language!("zh", "中文"),
    language!("ja", "日本語"),
    language!("ko", "한국어"),
    language!("th", "ไทย"),
    language!("ru", "Русский"),
    language!("hi", "हिन्दी"),
];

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

/// The language to use: the chosen one, else the system's ("pt-BR" is "pt"), else English.
pub fn pick(chosen: Option<&str>, system: &str) -> &'static str {
    let known = |code: &str| LANGUAGES.iter().map(|(c, ..)| *c).find(|c| *c == code);
    let of_system = system.split(['-', '_', '.']).next().unwrap_or_default().to_lowercase();
    chosen.and_then(known).or_else(|| known(&of_system)).unwrap_or("en")
}

pub fn table(language: &str) -> Texts {
    let english = read("en");
    let table = TextTable::new(english.clone(), Some(read(language)));
    Texts { language: language.into(), texts: english.into_keys().map(|key| (key.clone(), table.get(&key))).collect() }
}

/// From now on the crates below the interface speak this language.
pub fn speak(texts: &Texts) {
    let texts = texts.texts.clone();
    text::set_lookup(move |key| texts.get(key).cloned());
}

fn read(language: &str) -> HashMap<String, String> {
    let files = LANGUAGES.iter().find(|(code, ..)| *code == language).map(|(_, _, files)| files);
    let parsed = |json: &&str| serde_json::from_str::<HashMap<String, String>>(json).expect("the tests check the files");
    files.into_iter().flatten().flat_map(parsed).collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use uk_core::localization::placeholders_match;

    use super::*;

    #[test]
    fn the_chosen_language_then_the_systems_then_english() {
        assert_eq!(pick(Some("pl"), "de-AT"), "pl");
        assert_eq!(pick(None, "de-AT"), "de");
        assert_eq!(pick(None, "pt_BR.UTF-8"), "pt");
        assert_eq!(pick(Some("xx"), "nl"), "en");
    }

    #[test]
    fn a_missing_translation_shows_in_english() {
        let german = table("de").texts;
        assert_eq!(german["theme.Dark"], "Dunkel");
        // Ultrastar DJ has this one in English only
        assert_eq!(german["dj.playback_mode"], table("en").texts["dj.playback_mode"]);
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

    const OURS: [&str; 13] = [
        "add.",
        "app.",
        "column.status",
        "creator.",
        "editor.",
        "engine.",
        "fix.",
        "mode.",
        "party.",
        "recorder.nothing",
        "set.",
        "setup.",
        "step.",
    ];

    #[test]
    fn the_editor_and_the_app_do_not_use_one_key_for_two_texts() {
        let [app, editor] = LANGUAGES[0].2.map(|json| serde_json::from_str::<HashMap<String, String>>(json).unwrap());
        assert_eq!(read("en").len(), app.len() + editor.len());
    }

    /// Texts this app added: in every language, so that none is forgotten.
    #[test]
    fn our_own_texts_are_translated_everywhere() {
        for (code, ..) in LANGUAGES {
            let texts: BTreeMap<_, _> = read(code).into_iter().collect();
            for key in read("en").keys().filter(|k| OURS.iter().any(|p| k.starts_with(p))) {
                assert!(texts.get(key).is_some_and(|t| !t.trim().is_empty()), "{code}: {key}");
            }
        }
    }
}
