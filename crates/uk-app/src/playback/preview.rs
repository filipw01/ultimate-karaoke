use std::sync::Mutex;

use chrono::{TimeDelta, Utc};
use serde::{Deserialize, Serialize};
use uk_core::localization::text;
use uk_core::songbook::LookupAllowance;
use uk_core::songs::Song;
use uk_media::youtube::YouTubeResolver;
use uk_media::{MediaError, MediaPlan, MediaState, SongMedia, resolve};

use super::loader::{Loader, Place};
use super::{LoadError, Media, Problem, Screen, ScreenPass};
use crate::{core_now_sec, lock};

/// The picture is small in the DJ's window.
const MAX_HEIGHT: u32 = 360;

// Videos that are no songs yet: at most 20 new lookups an hour, beside the phones' 40 and the DJ's own songs. YouTube bore
// about 110 an hour in a test of three hours.
const LOOKUPS_AT_ONCE: u32 = 10;
const LOOKUP_EVERY: TimeDelta = TimeDelta::minutes(3);

/// The song in the DJ's headphones.
pub struct Preview {
    loader: Loader,
    allowance: Mutex<LookupAllowance>,
    changed: Box<dyn Fn() + Send + Sync>,
}

/// Between two views the position goes on by itself while it plays.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PreviewView {
    pub song_id: Option<String>,
    pub is_loading: bool,
    pub is_playing: bool,
    pub at_core_sec: f64,
    pub position_sec: f64,
    /// 0 while it is not known.
    pub length_sec: f64,
}

impl Preview {
    pub(super) fn new(media: &Media, changed: impl Fn() + Send + Sync + 'static) -> Self {
        let allowance = Mutex::new(LookupAllowance::new(LOOKUPS_AT_ONCE, LOOKUP_EVERY));
        Self { loader: Loader::new(media.preview.clone()), allowance, changed: Box::new(changed) }
    }

    /// Loads a song and plays it. `song`: the row of the library, shown while it loads. Waits for `resolve` and the player.
    pub fn load(&self, song: &Song, resolve: impl FnOnce() -> Result<Song, Problem>) -> Result<(), LoadError> {
        self.loader.load(self, Some(song.clone()), resolve)
    }

    /// Plays a YouTube video that is no song yet: the editor shows it before it is chosen. A new lookup is refused when there
    /// were too many, or when it would be in the way of the stage.
    pub fn load_video(&self, video_id: &str, youtube: &YouTubeResolver, stage_is_loading: bool) -> Result<(), LoadError> {
        let video = Song { id: format!("youtube::{video_id}"), youtube_id: Some(video_id.into()), ..Song::default() };
        self.loader.load(self, Some(video.clone()), || {
            // During its pause YouTube isn't asked anyway, and the resolver says why.
            if youtube.has_answer(video_id) || youtube.is_paused() {
                return Ok(video);
            }
            if stage_is_loading {
                let english = "A song is being loaded for the stage. Try again in a moment.";
                return Err(Problem::passing(text::get("preview.video_stage_loads", english)));
            }
            if !lock(&self.allowance).try_take(Utc::now()) {
                let english = "Too many new videos in a short time: YouTube would stop answering. Try again in a few minutes.";
                return Err(Problem::passing(text::get("preview.video_not_now", english)));
            }
            Ok(video)
        })
    }

    /// The song stops loading; the player is empty then.
    pub fn cancel_load(&self) {
        self.loader.cancel_load();
    }

    /// Waits until the player has ended.
    pub fn close(&self) {
        // Nothing is ever in the way here.
        let _ = self.loader.unload(self);
    }

    pub fn toggle(&self) {
        let channel = &self.loader.channel;
        if channel.state() == MediaState::Playing { channel.pause() } else { channel.play() }
    }

    /// Also when the game fills the DJ's window: hidden under it the preview could be neither seen nor stopped, and with
    /// only a laptop both use the same speakers.
    pub fn pause(&self) {
        self.loader.channel.pause();
    }

    pub fn seek(&self, sec: f64) {
        self.loader.channel.seek(sec);
        (self.changed)();
    }

    /// 0–1, before the volume. For a meter.
    pub fn level_rms(&self) -> f64 {
        self.loader.channel.level_rms()
    }

    pub fn song(&self) -> Option<Song> {
        self.loader.song()
    }

    pub fn show_on(&self, screen: impl Screen) -> ScreenPass {
        ScreenPass::new(&self.loader.channel, screen)
    }

    pub fn view(&self) -> PreviewView {
        let channel = &self.loader.channel;
        let gap_sec = channel.plan().map_or(0.0, |plan| plan.audio_origin_sec());
        PreviewView {
            song_id: self.loader.song().map(|song| song.id),
            is_loading: self.loader.is_loading(),
            is_playing: channel.state() == MediaState::Playing,
            at_core_sec: core_now_sec(),
            position_sec: channel.clock().map_or(0.0, |clock| clock.position_sec()),
            length_sec: channel.duration_sec().map_or(0.0, |sec| (sec - gap_sec).max(0.0)),
        }
    }

    pub(super) fn is_heard(&self) -> bool {
        matches!(self.loader.channel.state(), MediaState::Playing | MediaState::Buffering)
    }
}

impl Place for Preview {
    /// The whole song, also what `#START` and `#END` cut off: the DJ looks for a place in it.
    fn plan(&self, song: &Song) -> Result<MediaPlan, MediaError> {
        let sound = [&song.audio_path, &song.vocals_path, &song.instrumental_path];
        let audio_path = sound.into_iter().flatten().find(|path| !path.is_empty()).map(Into::into);
        resolve(&SongMedia { audio_path, start_sec: None, end_sec: None, ..SongMedia::of(song) }, MAX_HEIGHT)
    }

    fn ready(&self, _: &Song, _: u64) -> Result<(), Problem> {
        self.loader.channel.play();
        Ok(())
    }

    fn changed(&self) {
        (self.changed)();
    }
}
