//! USDB (usdb.animux.de), ported from Ultrastar DJ (see `PORTING.md`): login, the song list and its changes, and song
//! texts, fetched when a song is loaded and kept on disk, or downloaded ahead at a pace the site can bear.
//!
//! Everything here is `async` on Tokio and can be dropped at any time. The app starts [`UsdbTextDownloader::run`] as a
//! task and passes on [`UsdbEvent`]s.

mod changes;
mod client;
mod file_move;
pub mod html;
mod service;
mod status;
mod text_downloader;
mod text_store;

pub use client::HttpUsdbClient;
pub use service::{OnUsdbEvent, UsdbEvent, UsdbService};
pub use status::UsdbStatus;
pub use text_downloader::{DownloadPace, OnDownloadProgress, TextsProgress, UsdbTextDownloader};
pub use text_store::UsdbTextStore;
