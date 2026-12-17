use serde::{Deserialize, Serialize};

use super::WindowPlacement;

/// Identifies one of the two singer screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DisplayId {
    Beamer1,
    Beamer2,
}

impl DisplayId {
    /// "Display 1", "Display 2".
    pub fn number(self) -> i32 {
        match self {
            Self::Beamer1 => 1,
            Self::Beamer2 => 2,
        }
    }
}

/// Persisted configuration of one singer screen. The open/closed state is runtime-only and lives in the display service.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayConfig {
    pub id: DisplayId,
    /// Players (1–4) rendered on this screen. A player appears on at most one display.
    #[serde(default)]
    pub player_ids: Vec<i32>,
    /// Where its window was when last closed — "Open" puts it there again if that screen is connected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement: Option<WindowPlacement>,
}

impl DisplayConfig {
    pub fn new(id: DisplayId, player_ids: Vec<i32>) -> Self {
        Self { id, player_ids, placement: None }
    }
}
