use serde::{Deserialize, Serialize};

/// Something to tell the DJ, in the interface's language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Notice {
    pub kind: NoticeKind,
    pub title: String,
    pub detail: String,
    /// For a button.
    pub action: Option<NoticeAction>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum NoticeKind {
    Info,
    Warning,
}

/// What the DJ can do about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum NoticeAction {
    /// In the Audio Input panel.
    Calibrate,
}

impl Notice {
    pub fn info(title: impl Into<String>, detail: impl Into<String>) -> Self {
        Self { kind: NoticeKind::Info, title: title.into(), detail: detail.into(), action: None }
    }

    pub fn warning(title: impl Into<String>, detail: impl Into<String>) -> Self {
        Self { kind: NoticeKind::Warning, title: title.into(), detail: detail.into(), action: None }
    }

    pub fn with_action(self, action: NoticeAction) -> Self {
        Self { action: Some(action), ..self }
    }
}
