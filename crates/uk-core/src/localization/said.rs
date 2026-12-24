use std::fmt;
use std::ops::Deref;

use serde::{Deserialize, Serialize};

use super::text::{self, TextArg};

/// A text in the interface's language, and what makes it again in another: the page shows `key` with `args` in the
/// language of the moment, then `after` as it is (a name, the words of an error). Without a key: `text` as it is.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Said {
    pub text: String,
    pub key: Option<String>,
    pub args: Vec<SaidArg>,
    pub after: String,
}

/// [`TextArg`], for the page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(untagged)]
pub enum SaidArg {
    Text(String),
    Number(f64),
}

impl From<SaidArg> for TextArg {
    fn from(arg: SaidArg) -> Self {
        match arg {
            SaidArg::Text(text) => Self::Text(text),
            SaidArg::Number(number) => Self::Number(number),
        }
    }
}

impl Said {
    /// [`text::get`].
    pub fn get(key: &str, english: &str) -> Self {
        Self { text: text::get(key, english), key: Some(key.to_owned()), ..Self::default() }
    }

    /// [`text::format`].
    pub fn format(key: &str, english: &str, args: &[TextArg]) -> Self {
        let said = args.iter().map(|arg| match arg {
            TextArg::Text(text) => SaidArg::Text(text.clone()),
            TextArg::Number(number) => SaidArg::Number(*number),
        });
        Self { text: text::format(key, english, args), key: Some(key.to_owned()), args: said.collect(), after: String::new() }
    }

    /// `text` made elsewhere of `key` with `args`.
    pub fn keyed(text: String, key: &str, args: Vec<SaidArg>) -> Self {
        Self { text, key: Some(key.to_owned()), args, after: String::new() }
    }

    /// With `raw` after it, in no language.
    pub fn then(self, raw: &str) -> Self {
        Self { text: self.text + raw, after: self.after + raw, ..self }
    }

    /// In another language: `find` has its texts by key. Without a key, or with one that language lacks, as it is.
    pub fn in_language(&self, find: impl FnOnce(&str) -> Option<String>) -> String {
        let Some(template) = self.key.as_deref().and_then(find) else { return self.text.clone() };
        let args: Vec<_> = self.args.iter().cloned().map(TextArg::from).collect();
        text::fill(&template, &args) + &self.after
    }

    pub fn as_str(&self) -> &str {
        &self.text
    }
}

impl From<String> for Said {
    fn from(text: String) -> Self {
        Self { text, ..Self::default() }
    }
}

impl From<&str> for Said {
    fn from(text: &str) -> Self {
        text.to_owned().into()
    }
}

impl Deref for Said {
    type Target = str;
    fn deref(&self) -> &str {
        &self.text
    }
}

impl fmt::Display for Said {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl PartialEq<str> for Said {
    fn eq(&self, other: &str) -> bool {
        self.text == other
    }
}

impl PartialEq<&str> for Said {
    fn eq(&self, other: &&str) -> bool {
        self.text == *other
    }
}

impl PartialEq<Said> for &str {
    fn eq(&self, other: &Said) -> bool {
        *self == other.text
    }
}

impl PartialEq<Said> for String {
    fn eq(&self, other: &Said) -> bool {
        *self == other.text
    }
}

impl From<Said> for String {
    fn from(said: Said) -> Self {
        said.text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_said_again_in_another_language() {
        let polish = |key: &str| (key == "song.gone").then(|| "Nie ma: {0}".to_owned());
        let said = Said::format("song.gone", "Gone: {0}", &["a.mp3".into()]).then(" (E5)");
        assert_eq!(said, "Gone: a.mp3 (E5)");
        assert_eq!(said.in_language(polish), "Nie ma: a.mp3 (E5)");
        assert_eq!(Said::get("song.other", "Other").in_language(polish), "Other", "that language lacks it");
        assert_eq!(Said::from("mpv: no").in_language(polish), "mpv: no", "in no language");
    }
}
