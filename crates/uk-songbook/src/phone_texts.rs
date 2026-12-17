use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;

use axum::body::Bytes;
use serde::Serialize;

const ENGLISH: &str = "en";

/// The app's languages: the name of the file and the name in itself, so everyone finds theirs in the list.
pub const LANGUAGES: [(&str, &str); 13] = [
    (ENGLISH, "English"),
    ("de", "Deutsch"),
    ("fr", "Français"),
    ("it", "Italiano"),
    ("es", "Español"),
    ("pt", "Português (Brasil)"),
    ("pl", "Polski"),
    ("zh", "中文（简体）"),
    ("ja", "日本語"),
    ("ko", "한국어"),
    ("th", "ภาษาไทย"),
    ("ru", "Русский"),
    ("hi", "हिन्दी"),
];

/// What the pages use. The guests' own texts are there without their prefix too: the guests' page asks for "search", the
/// DJ's for "guest.search".
const PREFIXES: [&str; 11] = [
    "guest.",
    "dj.",
    "difficulty.",
    "duet.",
    "game_player.",
    "queue.",
    "display.",
    "songbook.",
    "player.",
    "library.",
    "session.",
];

type Texts = BTreeMap<String, String>;

/// The phone pages' words, each phone in its own language.
#[derive(Debug, Clone)]
pub struct PhoneTexts {
    /// What a phone gets, by language.
    answers: HashMap<&'static str, Bytes>,
}

#[derive(Serialize)]
struct Answer<'a> {
    lang: &'a str,
    texts: BTreeMap<&'a str, &'a str>,
    languages: Vec<Language<'a>>,
}

#[derive(Serialize)]
struct Language<'a> {
    code: &'a str,
    name: &'a str,
}

impl PhoneTexts {
    /// Reads the language files in `folder` ("en.json", …). One that is missing or damaged only takes its language off
    /// the list.
    pub fn read(folder: &Path) -> Self {
        let english = read(folder, ENGLISH).unwrap_or_default();
        let others = LANGUAGES.iter().skip(1).filter_map(|&(code, name)| Some((code, name, read(folder, code)?)));
        let mut all = vec![(LANGUAGES[0].0, LANGUAGES[0].1, Texts::new())];
        all.extend(others);

        let answer = |code, translated: &Texts| {
            let texts = english.iter().filter(|(key, _)| PREFIXES.iter().any(|prefix| key.starts_with(prefix)));
            let texts = texts.flat_map(|(key, english)| {
                let text = translated.get(key).filter(|text| !text.trim().is_empty()).unwrap_or(english);
                [Some(key.as_str()), key.strip_prefix("guest.")].into_iter().flatten().map(move |key| (key, text.as_str()))
            });
            let languages = all.iter().map(|&(code, name, _)| Language { code, name }).collect();
            serde_json::to_vec(&Answer { lang: code, texts: texts.collect(), languages }).unwrap_or_default()
        };
        let answers = all.iter().map(|(code, _, texts)| (*code, answer(code, texts).into())).collect();
        Self { answers }
    }

    /// The JSON for a phone. `accepted`: what it asks for ("de-CH,de,en;q=0.8"). The first that the app has, else English.
    pub fn answer(&self, accepted: Option<&str>) -> Bytes {
        let asked = accepted.unwrap_or_default().split(',');
        let codes = asked.map(|l| l.split([';', '-']).next().unwrap_or_default().trim().to_ascii_lowercase());
        let answer = codes.filter_map(|code| self.answers.get(code.as_str())).next();
        answer.unwrap_or(&self.answers[ENGLISH]).clone()
    }
}

fn read(folder: &Path, code: &str) -> Option<Texts> {
    let path = folder.join(format!("{code}.json"));
    let texts = fs::read(&path).map_err(|e| e.to_string());
    let texts = texts.and_then(|json| serde_json::from_slice(&json).map_err(|e| e.to_string()));
    texts.inspect_err(|e| log::warn!("No songbook texts from {}: {e}", path.display())).ok()
}
