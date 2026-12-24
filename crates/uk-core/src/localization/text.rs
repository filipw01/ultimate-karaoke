//! Texts of the core (song checks, error explanations, ratings, player names). Each call carries its English text; the
//! app sets the lookup to its language files (key → translation, `None` when there is none), so the core and the crates
//! around it stay free of interface concerns and their tests see English.

use std::sync::{Arc, PoisonError, RwLock};

type Lookup = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

static LOOKUP: RwLock<Option<Lookup>> = RwLock::new(None);

/// Set once at start and again when the language changes. Not for use in audio callbacks, nor is reading a text.
pub fn set_lookup(lookup: impl Fn(&str) -> Option<String> + Send + Sync + 'static) {
    *LOOKUP.write().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(lookup));
}

/// The text in the interface's language, or `english`.
pub fn get(key: &str, english: &str) -> String {
    let lookup = LOOKUP.read().unwrap_or_else(PoisonError::into_inner).clone();
    lookup.and_then(|find| find(key)).unwrap_or_else(|| english.to_owned())
}

/// Like [`get`], with the placeholders filled in: `{0}`, `{1:N0}` (28,804), `{2:F1}` (0.5). `{{` and `}}` are braces.
pub fn format(key: &str, english: &str, args: &[TextArg]) -> String {
    fill(&get(key, english), args)
}

/// A value for a placeholder.
#[derive(Debug, Clone, PartialEq)]
pub enum TextArg {
    Text(String),
    Number(f64),
}

impl From<&str> for TextArg {
    fn from(value: &str) -> Self {
        Self::Text(value.to_owned())
    }
}

impl From<String> for TextArg {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl From<i32> for TextArg {
    fn from(value: i32) -> Self {
        Self::Number(f64::from(value))
    }
}

impl From<usize> for TextArg {
    fn from(value: usize) -> Self {
        Self::Number(value as f64)
    }
}

impl From<f64> for TextArg {
    fn from(value: f64) -> Self {
        Self::Number(value)
    }
}

/// A placeholder without a value, or with a format not known here, must never break a text: the first stays visible,
/// the second shows the plain value.
pub(super) fn fill(template: &str, args: &[TextArg]) -> String {
    let mut filled = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(at) = rest.find(['{', '}']) {
        filled.push_str(&rest[..at]);
        let brace = &rest[at..=at];
        rest = &rest[at + 1..];
        if let Some(after) = rest.strip_prefix(brace) {
            filled.push_str(brace);
            rest = after;
            continue;
        }

        match rest.split_once('}').filter(|_| brace == "{") {
            Some((inside, after)) => {
                let (index, format) = inside.split_once(':').unwrap_or((inside, ""));
                match index.trim().parse::<usize>().ok().and_then(|i| args.get(i)) {
                    Some(arg) => filled.push_str(&show(arg, format)),
                    None => filled.push_str(&format!("{{{inside}}}")),
                }
                rest = after;
            }
            None => filled.push_str(brace),
        }
    }

    filled + rest
}

fn show(arg: &TextArg, format: &str) -> String {
    let number = match arg {
        TextArg::Text(text) => return text.clone(),
        TextArg::Number(number) => *number,
    };
    let decimals = || format.get(1..).and_then(|d| d.parse::<u8>().ok()).map_or(2, usize::from);
    match format.chars().next() {
        Some('N' | 'n') => group_thousands(&fixed(number, decimals())),
        Some('F' | 'f') => fixed(number, decimals()),
        Some('0') => pattern(number, format),
        _ => number.to_string(),
    }
}

/// Halves round away from zero, as people expect (Rust's own formatting rounds 2.5 to "2").
fn fixed(number: f64, decimals: usize) -> String {
    let scale = 10f64.powi(decimals as i32);
    let rounded = (number * scale).round() / scale;
    format!("{:.decimals$}", if rounded.is_finite() { rounded } else { number })
}

/// "0", "0.0" or "0.#": a `0` is a decimal always shown, a `#` one shown unless it is zero.
fn pattern(number: f64, format: &str) -> String {
    let decimals = format.split_once('.').map_or("", |(_, decimals)| decimals);
    let mut shown = fixed(number, decimals.len());
    for _ in decimals.chars().rev().take_while(|c| *c == '#') {
        if !shown.ends_with('0') {
            break;
        }
        shown.pop();
    }

    shown.trim_end_matches('.').to_owned()
}

fn group_thousands(number: &str) -> String {
    let digits_at = usize::from(number.starts_with('-'));
    let digits_end = number.find('.').unwrap_or(number.len());
    let mut grouped = String::with_capacity(number.len() + 4);
    for (i, c) in number.char_indices() {
        if i > digits_at && i < digits_end && (digits_end - i).is_multiple_of(3) {
            grouped.push(',');
        }

        grouped.push(c);
    }

    grouped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_placeholders_in_any_order() {
        assert_eq!(fill("{1} sur {0}", &[2.into(), "x".into()]), "x sur 2");
    }

    #[test]
    fn numbers_follow_the_format() {
        let cases = [
            ("{0}", 28804.0, "28804"),
            ("{0:N0}", 28804.0, "28,804"),
            ("{0:N0}", -1234567.0, "-1,234,567"),
            ("{0:N0}", 999.0, "999"),
        ];
        for (template, value, expected) in cases {
            assert_eq!(fill(template, &[value.into()]), expected);
        }
        assert_eq!(fill("{0:F0} {0:F1} {0:N1}", &[2.5.into()]), "3 2.5 2.5");
        assert_eq!(fill("{0:0.#} {1:0.#} {1:0.0} {0:0}", &[2.53.into(), 2.0.into()]), "2.5 2 2.0 3");
    }

    #[test]
    fn damaged_placeholders_stay_visible() {
        assert_eq!(fill("{0} {3} {x} {", &[1.into()]), "1 {3} {x} {");
        assert_eq!(fill("{{0}} }", &[1.into()]), "{0} }");
    }
}
