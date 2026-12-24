use serde::{Deserialize, Serialize};
use uk_core::localization::Said;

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
