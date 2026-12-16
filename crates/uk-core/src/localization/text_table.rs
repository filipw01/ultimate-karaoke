use std::collections::{BTreeSet, HashMap};

use crate::casing::is_letter;

/// The app's texts in one language: the translation where there is one, else English (a new text shows in English until
/// it is translated), else the key in ⟦brackets⟧ so a forgotten one is noticed.
#[derive(Debug, Clone, Default)]
pub struct TextTable {
    english: HashMap<String, String>,
    translated: Option<HashMap<String, String>>,
}

impl TextTable {
    pub fn new(english: HashMap<String, String>, translated: Option<HashMap<String, String>>) -> Self {
        Self { english, translated }
    }

    pub fn get(&self, key: &str) -> String {
        let translation = self.translated.as_ref().and_then(|t| t.get(key)).filter(|t| !t.trim().is_empty());
        translation.or_else(|| self.english.get(key)).cloned().unwrap_or_else(|| format!("⟦{key}⟧"))
    }
}

/// The test language for layout (developer mode): every text about 40 % longer, accented and in brackets, so a label
/// that is too narrow cuts off its "]" and a text that was never moved to the language files shows without brackets.
pub fn pseudo(english: &str) -> String {
    const PLAIN: &str = "abcdeghiklmnorstuyzABCDEGHIKLNORSTUYZ";
    const ACCENTED: &str = "àƀçđéĝĥîķĺɱñöŕšţûýžÀßÇĐÉĜĤÎĶĹÑÖŔŠŢÛÝŽ";

    let mut text = String::from("[");
    let mut letters = 0;
    let mut accent = |plain: &str, text: &mut String| {
        for c in plain.chars() {
            text.push(PLAIN.chars().zip(ACCENTED.chars()).find(|(p, _)| *p == c).map_or(c, |(_, accented)| accented));
            letters += usize::from(is_letter(c));
        }
    };

    // Placeholders like {0:N0} stay as they are — they are filled in later.
    let mut rest = english;
    while let Some((start, end)) = next_braces(rest) {
        accent(&rest[..start], &mut text);
        text.push_str(&rest[start..end]);
        rest = &rest[end..];
    }
    // An open brace without its end: a damaged placeholder, left as it is.
    if rest.starts_with('{') {
        text.push_str(rest);
    } else {
        accent(rest, &mut text);
    }

    // German runs about a third longer than English; a little more so nothing slips through.
    let padding = ((letters as f64 * 0.4).ceil() as usize).max(2);
    text + " " + &"~".repeat(padding) + "]"
}

/// A translation must keep the English text's {0} placeholders, or a value is lost.
pub fn placeholders_match(english: &str, translated: &str) -> bool {
    placeholders(english) == placeholders(translated)
}

fn placeholders(text: &str) -> BTreeSet<&str> {
    let mut indexes = BTreeSet::new();
    let mut rest = text;
    while let Some((_, inside)) = rest.split_once('{') {
        let digits = &inside[..inside.find(|c: char| !c.is_ascii_digit()).unwrap_or(inside.len())];
        // "{0 of {1}" is one damaged placeholder, not two.
        rest = match inside.split_once('}') {
            Some((_, after)) if !digits.is_empty() => {
                indexes.insert(digits);
                after
            }
            _ => inside,
        };
    }

    indexes
}

/// Start and end of the next "{…}".
fn next_braces(text: &str) -> Option<(usize, usize)> {
    let start = text.find('{')?;
    let end = start + text[start..].find('}')? + 1;
    Some((start, end))
}
