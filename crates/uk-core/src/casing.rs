//! Text comparison and character classes as .NET has them (`StringComparison.OrdinalIgnoreCase`, `ToLowerInvariant`,
//! `char.IsLetterOrDigit`): one character maps to one character, independent of the system's language. Rust's own
//! `to_lowercase` / `is_alphanumeric` differ ("ß" → "SS", vowel signs and "²" count as alphanumeric).

use std::cmp::Ordering;

use unicode_general_category::{GeneralCategory, get_general_category};

/// Upper case of one character; a character whose upper case is longer ("ß") stays as it is.
pub(crate) fn upper(c: char) -> char {
    if c.is_ascii() {
        return c.to_ascii_uppercase();
    }

    match c {
        // .NET's invariant casing leaves the dotless ı and the long ſ alone.
        'ı' | 'ſ' => c,
        // Greek letters with a small iota below have a one-character form (ᾳ → ᾼ), which Rust spells out.
        '\u{1f80}'..='\u{1f87}' | '\u{1f90}'..='\u{1f97}' | '\u{1fa0}'..='\u{1fa7}' => shifted(c, 8),
        '\u{1fb3}' | '\u{1fc3}' | '\u{1ff3}' => shifted(c, 9),
        _ => single(c.to_uppercase(), c),
    }
}

/// Lower case of one character. "İ" stays as it is: its lower case is two characters.
pub(crate) fn lower(c: char) -> char {
    if c.is_ascii() { c.to_ascii_lowercase() } else { single(c.to_lowercase(), c) }
}

fn shifted(c: char, by: u32) -> char {
    char::from_u32(u32::from(c) + by).unwrap_or(c)
}

fn single(mut mapped: impl Iterator<Item = char>, original: char) -> char {
    match (mapped.next(), mapped.next()) {
        (Some(c), None) => c,
        _ => original,
    }
}

pub(crate) fn lower_str(text: &str) -> String {
    text.chars().map(lower).collect()
}

/// Equal but for upper and lower case, also of letters like "É".
pub fn eq_ignore_case(a: &str, b: &str) -> bool {
    if a.is_ascii() && b.is_ascii() {
        return a.eq_ignore_ascii_case(b);
    }

    a.chars().map(upper).eq(b.chars().map(upper))
}

/// Order of the library lists: by the upper-case characters, so "_" sorts after the letters.
pub(crate) fn cmp_ignore_case(a: &str, b: &str) -> Ordering {
    a.chars().map(upper).cmp(b.chars().map(upper))
}

/// A key under which texts differing only in case are equal (for maps and sets).
pub(crate) fn case_key(text: &str) -> String {
    text.chars().map(upper).collect()
}

/// `prefix` is ASCII.
pub(crate) fn starts_with_ignore_case(text: &str, prefix: &str) -> bool {
    text.get(..prefix.len()).is_some_and(|start| start.eq_ignore_ascii_case(prefix))
}

pub(crate) fn is_letter(c: char) -> bool {
    use GeneralCategory::*;
    if c.is_ascii() {
        return c.is_ascii_alphabetic();
    }

    matches!(get_general_category(c), UppercaseLetter | LowercaseLetter | TitlecaseLetter | ModifierLetter | OtherLetter)
}

pub(crate) fn is_letter_or_digit(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_alphanumeric();
    }

    is_letter(c) || get_general_category(c) == GeneralCategory::DecimalNumber
}

/// An accent written as a separate character after its letter.
pub(crate) fn is_non_spacing_mark(c: char) -> bool {
    !c.is_ascii() && get_general_category(c) == GeneralCategory::NonspacingMark
}

/// A whole number written with digits only — no sign, no spaces.
pub(crate) fn parse_digits(text: &str) -> Option<i32> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }

    text.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn case_is_ignored_as_in_dotnet() {
        for (a, b, equal) in
            [("Éa", "éA", true), ("ž", "Ž", true), ("ᾳᾀᾧ", "ᾼᾈᾯ", true), ("ß", "SS", false), ("ı", "I", false), ("ſ", "s", false)]
        {
            assert_eq!(equal, eq_ignore_case(a, b), "{a} / {b}");
            assert_eq!(equal, case_key(a) == case_key(b), "{a} / {b}");
        }
    }
}
