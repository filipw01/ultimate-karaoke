use std::fmt;
use std::ops::Deref;

use serde::{Deserialize, Serialize};
use uk_core::localization::text::{self, TextArg};

/// Something to tell the host, in the interface's language. It follows a change of language: see [`Said`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Notice {
    pub kind: NoticeKind,
    pub title: Said,
    pub detail: Said,
    /// For a button.
    pub action: Option<NoticeAction>,
    /// It changes the singing right now (a microphone or the output lost or back): shown also while a song runs. All
    /// else waits for the pause, the result or the time between songs (docs/ui, rule 2).
    #[serde(default)]
    pub during_song: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum NoticeKind {
    Info,
    Warning,
}

/// What the host can do about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum NoticeAction {
    /// In the Audio Input panel.
    Calibrate,
}

impl Notice {
    pub fn info(title: impl Into<Said>, detail: impl Into<Said>) -> Self {
        Self { kind: NoticeKind::Info, title: title.into(), detail: detail.into(), action: None, during_song: false }
    }

    pub fn warning(title: impl Into<Said>, detail: impl Into<Said>) -> Self {
        Self { kind: NoticeKind::Warning, title: title.into(), detail: detail.into(), action: None, during_song: false }
    }

    /// Shown also while a song runs.
    pub fn during_song(self) -> Self {
        Self { during_song: true, ..self }
    }

    pub fn with_action(self, action: NoticeAction) -> Self {
        Self { action: Some(action), ..self }
    }
}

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
