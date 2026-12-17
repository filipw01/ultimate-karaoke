//! Enums of the crates below as the page sees them: they know nothing of the page's types.

use serde::{Deserialize, Serialize};
use specta::Type;
use uk_app::ports::Channel as CoreChannel;
use uk_core::game::{Difficulty as CoreDifficulty, LyricsHiding as CoreLyricsHiding};
use uk_core::playback::{PlayButton as CorePlayButton, PlaybackState as CorePlaybackState};
use uk_core::songs::{SearchScope as CoreSearchScope, UsdbTextsMode as CoreTextsMode};
use uk_store::documents::NoteBarStyle as CoreNoteBarStyle;

macro_rules! mirror {
    ($name:ident = $core:ident { $($value:ident),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
        pub enum $name { $($value),+ }

        impl From<$core> for $name {
            fn from(value: $core) -> Self {
                match value { $($core::$value => Self::$value),+ }
            }
        }

        impl From<$name> for $core {
            fn from(value: $name) -> Self {
                match value { $($name::$value => Self::$value),+ }
            }
        }
    };
}

mirror!(Difficulty = CoreDifficulty { Easy, Medium, Hard });
mirror!(LyricsHiding = CoreLyricsHiding { None, LastWord, EveryThirdWord, EveryOtherWord, AllButFirstWord, All });
mirror!(NoteBarStyle = CoreNoteBarStyle { White, Black });
mirror!(OutputChannel = CoreChannel { Game, Preview });
mirror!(PlaybackState = CorePlaybackState { Idle, Loaded, Preview, Countdown, Playing, Paused, Score });
mirror!(PlayButton = CorePlayButton { Play, Pause, Resume });
mirror!(SearchScope = CoreSearchScope { All, Artist, Title });
mirror!(TextsMode = CoreTextsMode { Loaded, Favourites, All });
