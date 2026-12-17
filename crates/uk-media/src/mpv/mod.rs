//! The player over libmpv. Nothing outside this module knows mpv's names. libmpv is loaded at run time, so building
//! needs neither its headers nor the library.

mod api;
mod player;
mod stream;

use std::path::PathBuf;
use std::sync::Arc;

use crate::frames::FrameSource;
use crate::player::{MediaPlayer, PlayerEvents, PlayerFactory};
use crate::types::MediaError;
use crate::youtube::YouTubeResolver;

pub use player::MpvPlayer;

/// Makes mpv players that share one [`YouTubeResolver`], so preview and game look a song up once.
pub struct MpvPlayerFactory {
    youtube: YouTubeResolver,
}

impl MpvPlayerFactory {
    /// Loads libmpv: first from `library_dirs` (the one the app ships), then wherever the system finds it. The first call
    /// of the program decides.
    pub fn new(library_dirs: &[PathBuf], youtube: YouTubeResolver) -> Result<Self, MediaError> {
        api::load(library_dirs)?;
        Ok(Self { youtube })
    }

    /// libmpv's client API, for example `2.5`.
    pub fn version(&self) -> String {
        api::version()
    }
}

impl PlayerFactory for MpvPlayerFactory {
    fn create(&self, name: &str, picture: Option<FrameSource>, events: PlayerEvents) -> Result<Arc<dyn MediaPlayer>, MediaError> {
        Ok(Arc::new(MpvPlayer::new(name, picture, events, self.youtube.clone())?))
    }
}
