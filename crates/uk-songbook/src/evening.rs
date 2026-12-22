//! Tonight's singers as the phones see and change them (D22): names, each with its own phone or none. The app keeps
//! them ([`SongbookBackend::evening`](crate::SongbookBackend::evening)), as the TV shows them too.

use std::fmt;

use serde::Serialize;
use uk_core::game::Difficulty;
use uk_core::players::{EveningSingers, NameRefused, PlayerConfig};

/// What a phone changes in tonight's singers. Every phone may do every one of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SingerChange {
    /// The phone joins with a name, or changes the name it joined with ([`EveningSingers::join`]).
    Join {
        client_id: String,
        name: String,
    },
    /// "That's me": a name of tonight moves to this phone ([`EveningSingers::claim`]).
    Claim {
        client_id: String,
        name: String,
        /// Also from another phone: its guest was asked.
        from_phone: bool,
    },
    /// A name for somebody without a phone.
    Add {
        name: String,
    },
    Rename {
        old: String,
        new: String,
    },
    Difficulty {
        name: String,
        difficulty: Option<Difficulty>,
    },
    Remove {
        name: String,
    },
}

impl SingerChange {
    /// Makes the change by the rules of [`EveningSingers`], with the microphones as they are set up. The name as kept,
    /// the one removed.
    pub fn apply(self, singers: &mut EveningSingers, mics: &[PlayerConfig]) -> Result<String, SingerRefused> {
        match self {
            Self::Join { client_id, name } => Ok(singers.join(&name, &client_id, mics)?),
            Self::Claim { client_id, name, from_phone } => {
                let other =
                    singers.find(&name).ok_or(SingerRefused::Unknown)?.client_id.as_ref().is_some_and(|id| *id != client_id);
                if other && !from_phone {
                    return Err(SingerRefused::HasPhone);
                }
                singers.claim(&name, &client_id).ok_or(SingerRefused::Unknown)
            }
            Self::Add { name } => Ok(singers.add(&name, None, mics)?),
            Self::Rename { old, new } => singers.rename(&old, &new, mics)?.ok_or(SingerRefused::Unknown),
            Self::Difficulty { name, difficulty } => {
                let kept = singers.find(&name).ok_or(SingerRefused::Unknown)?.name.clone();
                singers.set_difficulty(&kept, difficulty);
                Ok(kept)
            }
            Self::Remove { name } => {
                let kept = singers.find(&name).map(|singer| singer.name.clone()).ok_or(SingerRefused::Unknown)?;
                singers.remove(&kept);
                Ok(kept)
            }
        }
    }
}

/// Why a change was not made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SingerRefused {
    Name(NameRefused),
    /// Nobody has that name (any more).
    Unknown,
    /// The name belongs to another phone: ask before it moves.
    HasPhone,
    /// The app does not keep singers yet.
    Later,
}

impl From<NameRefused> for SingerRefused {
    fn from(refused: NameRefused) -> Self {
        Self::Name(refused)
    }
}

/// A code the page words in the phone's language.
impl fmt::Display for SingerRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Name(NameRefused::Empty) => "empty",
            Self::Name(NameRefused::Taken) => "taken",
            Self::Name(NameRefused::MicName) => "mic_name",
            Self::Unknown => "unknown",
            Self::HasPhone => "has_phone",
            Self::Later => "later",
        })
    }
}

/// A singer as every phone sees them: never another phone's id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhoneSinger {
    pub name: String,
    /// They joined from a phone of their own.
    pub has_phone: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub difficulty: Option<Difficulty>,
}

impl PhoneSinger {
    pub fn all(singers: &EveningSingers) -> Vec<Self> {
        singers
            .all()
            .iter()
            .map(|s| Self { name: s.name.clone(), difficulty: s.difficulty, has_phone: s.client_id.is_some() })
            .collect()
    }
}
