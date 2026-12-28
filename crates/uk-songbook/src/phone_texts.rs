use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;
use std::sync::Arc;

use axum::body::Bytes;
use serde::Serialize;
use uk_core::localization::Said;

const ENGLISH: &str = "en";

/// The app's languages: the name of the file and the name in itself, so everyone finds theirs in the list.
pub const LANGUAGES: [(&str, &str); 2] = [(ENGLISH, "English"), ("pl", "Polski")];

/// The page's own words.
const PREFIXES: [&str; 2] = ["sofa.", "difficulty."];
/// The app's words that a phone shows too: one of the page's labels, and the codes with which a command is refused. Each phone
/// loads them all with the page, so no others.
const SHARED: [&str; 16] = [
    "library.blacklisted_tip",
    "library.filter_favourites",
    "queue.queue_empty_add_songs",
    "transport.gone",
    "transport.instrumental",
    "transport.load_blocked",
    "transport.mix_knob",
    "transport.pause",
    "transport.play",
    "transport.players_changed_assign_voices",
    "transport.resume",
    "transport.send_failed",
    "transport.skip_not_now",
    "transport.speed_round_controls_speed",
    "transport.speed_tip",
    "transport.vocals",
];

type Texts = BTreeMap<String, String>;

/// The phone pages' words, each phone in its own language.
#[derive(Debug, Clone)]
pub struct PhoneTexts {
    /// What a phone gets, by language.
    answers: HashMap<&'static str, Bytes>,
    /// All texts of the app, by language.
    texts: Arc<HashMap<&'static str, Texts>>,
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
            let is_for_phones = |key: &str| PREFIXES.iter().any(|prefix| key.starts_with(prefix)) || SHARED.contains(&key);
            let texts = english.iter().filter(|(key, _)| is_for_phones(key));
            let texts = texts.map(|(key, english)| {
                let text = translated.get(key).filter(|text| !text.trim().is_empty()).unwrap_or(english);
                (key.as_str(), text.as_str())
            });
            let languages = all.iter().map(|&(code, name, _)| Language { code, name }).collect();
            serde_json::to_vec(&Answer { lang: code, texts: texts.collect(), languages }).unwrap_or_default()
        };
        let answers = all.iter().map(|(code, _, texts)| (*code, answer(code, texts).into())).collect();
        let mut texts: HashMap<_, _> = all.into_iter().map(|(code, _, texts)| (code, texts)).collect();
        texts.insert(ENGLISH, english);
        Self { answers, texts: Arc::new(texts) }
    }

    /// The JSON for a phone. `accepted`: what it asks for ("pl-PL,pl,en;q=0.8"). The first that the app has, else English.
    pub fn answer(&self, accepted: Option<&str>) -> Bytes {
        self.answers[self.language(accepted)].clone()
    }

    /// The texts whose key starts with `prefix`, by language; English where one lacks it.
    pub(crate) fn starting_with(&self, prefix: &str) -> BTreeMap<&str, BTreeMap<&str, &str>> {
        let mut all = BTreeMap::new();
        for (code, texts) in self.texts.iter() {
            let english = self.texts[ENGLISH].iter().filter(|(key, _)| key.starts_with(prefix));
            let own = english.map(|(key, english)| {
                let text = texts.get(key).filter(|text| !text.trim().is_empty()).unwrap_or(english);
                (key.as_str(), text.as_str())
            });
            all.insert(*code, own.collect());
        }
        all
    }

    /// What the app said, in a phone's language, one line each. A text without a key, or that is not in the files, as it is.
    pub(crate) fn say(&self, accepted: &str, said: &[Said]) -> String {
        let texts = &self.texts[self.language(Some(accepted))];
        let lines = said.iter().map(|one| one.in_language(|key| texts.get(key).filter(|text| !text.trim().is_empty()).cloned()));
        lines.collect::<Vec<_>>().join("\n")
    }

    pub(crate) fn language(&self, accepted: Option<&str>) -> &'static str {
        let asked = accepted.unwrap_or_default().split(',');
        let mut codes = asked.map(|l| l.split([';', '-']).next().unwrap_or_default().trim().to_ascii_lowercase());
        codes.find_map(|code| self.answers.get_key_value(code.as_str())).map_or(ENGLISH, |(language, _)| language)
    }
}

fn read(folder: &Path, code: &str) -> Option<Texts> {
    let path = folder.join(format!("{code}.json"));
    let texts = fs::read(&path).map_err(|e| e.to_string());
    let texts = texts.and_then(|json| serde_json::from_slice(&json).map_err(|e| e.to_string()));
    texts.inspect_err(|e| log::warn!("No songbook texts from {}: {e}", path.display())).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_by_prefix_are_english_where_a_language_lacks_them() {
        let folder = tempfile::tempdir().unwrap();
        let write = |name: &str, json: &str| fs::write(folder.path().join(name), json).unwrap();
        write("en.json", r#"{"eight.a":"A","eight.b":"B","sofa.c":"C"}"#);
        write("pl.json", r#"{"eight.a":" ","eight.b":"Be"}"#);
        let texts = PhoneTexts::read(folder.path());
        let found = serde_json::to_string(&texts.starting_with("eight.")).unwrap();
        assert_eq!(r#"{"en":{"eight.a":"A","eight.b":"B"},"pl":{"eight.a":"A","eight.b":"Be"}}"#, found);
    }
}
