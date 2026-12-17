//! The singers' screens: what every open display is told, and when. [`GameScreens`] runs a song from "get ready" to the
//! scores; the view (`packages/game-view`) only draws what the [`GameMessage`]s say.

mod game_screens;
mod messages;
mod qr_code;
mod round;

pub use game_screens::{ClockReading, GameScreens, NextStep, SKIP_STEP_SEC, SyncTest};
pub use messages::{
    DisplayMessage, GameMessage, Lane, LyricsMessage, NoteBarStyle, PhraseMessage, ScoreMessage, ScoreRow, ScreenPlayer,
    ScreenSettings, SongMessage, SongbookCode, StageMessage, SungBeat, SyncTestMessage, TickMessage,
};
pub use qr_code::qr_modules;
pub use round::{MicReading, RoundSinger};
