//! User-facing texts made below the interface.

mod said;
pub mod text;
mod text_table;

pub use said::{Said, SaidArg};
pub use text_table::{TextTable, placeholders_match, pseudo};
