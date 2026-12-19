use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use serde::{Deserialize, Serialize};
use uk_core::localization::text;
use uk_core::songs::Song;
use uk_media::{ChannelKind, MediaError, MediaPlan, PlayerEvent, SongMedia, StaticBackground, resolve};

use super::loader::{Loader, Place};
use super::media::News;
use super::song::ChannelSong;
use super::{LoadError, Media, Preview, Problem, Screen, ScreenPass};
use crate::lock;
use crate::stage::Stage;

/// Enough for projectors.
const MAX_HEIGHT: u32 = 720;

#[derive(Debug, Clone, PartialEq)]
pub enum PlaybackEvent {
    /// Ask for [`Playback::view`] again.
    Changed,
    PreviewChanged,
    /// The song on stage broke off.
    Stopped {
        title: String,
        problem: Problem,
    },
}

/// What the DJ's window shows of the loaded song, besides the stage's view.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PlaybackView {
    pub is_loading: bool,
    /// Vocals and instrumental are separate files, so there are two faders, 0–1.
    pub has_separate_tracks: bool,
    pub vocals_gain: f64,
    pub instrumental_gain: f64,
    /// What to show behind the song where it has no video: its background or its cover.
    pub backdrop: Option<PathBuf>,
}

/// Takes a song from the library to the stage.
pub struct Playback {
    media: Arc<Media>,
    pub(super) inner: Arc<Inner>,
    preview: Arc<Preview>,
    /// For as long as the app runs.
    has_video: Mutex<Option<ScreenPass>>,
    thread: Option<JoinHandle<()>>,
}

type Tell = Arc<dyn Fn(PlaybackEvent) + Send + Sync>;
/// The drive a song is on, if it is not plugged in.
type MissingDrive = Box<dyn Fn(&Song) -> Option<String> + Send + Sync>;

pub(super) struct Inner {
    pub stage: Arc<Stage>,
    pub loader: Arc<Loader>,
    /// The faders' places, kept from song to song.
    faders: Mutex<(f64, f64)>,
    missing_drive: MissingDrive,
    tell: Tell,
}

impl Playback {
    /// `missing_drive`: the name of the drive a song is on, if it is not plugged in. `tell` is called from any thread, also
    /// from inside a call to this: pass the event on and return.
    pub fn start(
        media: Arc<Media>,
        stage: Arc<Stage>,
        missing_drive: impl Fn(&Song) -> Option<String> + Send + Sync + 'static,
        tell: impl Fn(PlaybackEvent) + Send + Sync + 'static,
    ) -> Self {
        let tell: Tell = Arc::new(tell);
        let of_preview = tell.clone();
        let preview = Arc::new(Preview::new(&media, move || of_preview(PlaybackEvent::PreviewChanged)));
        let inner = Arc::new(Inner {
            stage,
            loader: Arc::new(Loader::new(media.game.clone())),
            // The song as it was recorded. In DJ the instrumental starts at 0.
            faders: Mutex::new((1.0, 1.0)),
            missing_drive: Box::new(missing_drive),
            tell,
        });
        let received = lock(&media.received).take().expect("only one Playback for the media");
        let heard = inner.clone();
        let body = move || {
            for news in received {
                match news {
                    News::Player(ChannelKind::Game, event) => heard.game_event(event),
                    News::Player(ChannelKind::Editor, event) => heard.preview_event(&event),
                    // The music looks for itself.
                    News::Player(ChannelKind::Background, _) => {}
                    News::HasVideo(has_video) => heard.stage.set_has_video(has_video),
                    News::Closed => return,
                }
            }
        };
        let thread = thread::Builder::new().name("playback".into()).spawn(body).expect("the system has a thread left");
        let first = FirstFrame { news: Mutex::new(media.news.clone()), is_shown: AtomicBool::new(false) };
        let has_video = Mutex::new(Some(ScreenPass::new(&media.game, first)));
        Self { media, inner, preview, has_video, thread: Some(thread) }
    }

    pub fn preview(&self) -> &Arc<Preview> {
        &self.preview
    }

    /// Puts a song on stage, ready to play. A load that still runs ends; a song that is being sung is in the way. `song`: the
    /// row of the library. Waits for `resolve` (the song with its notes, checked) and for the player.
    pub fn load(&self, song: &Song, resolve: impl FnOnce() -> Result<Song, Problem>) -> Result<(), LoadError> {
        self.preview.close();
        self.inner.loader.load(&*self.inner, Some(song.clone()), resolve)
    }

    /// Nothing half-loaded stays: the stage is empty then.
    pub fn cancel_load(&self) {
        self.inner.loader.cancel_load();
    }

    /// Takes the song off the stage. Waits until its player has ended. Refused while it is sung.
    pub fn unload(&self) -> Result<(), Problem> {
        self.inner.loader.unload(&*self.inner)
    }

    /// The one on stage, or on its way there.
    pub fn song(&self) -> Option<Song> {
        self.inner.loader.song()
    }

    /// 0–1 each. Only for a song with separate tracks; the ones after it begin with the same.
    pub fn starting_gains(&self, vocals: f64, instrumental: f64) {
        *lock(&self.inner.faders) = (vocals, instrumental);
        self.set_track_gains(vocals, instrumental);
    }

    pub fn set_track_gains(&self, vocals: f64, instrumental: f64) {
        if self.media.game.has_separate_tracks() {
            self.media.game.set_track_gains(vocals, instrumental);
            *lock(&self.inner.faders) = self.media.game.track_gains();
            self.inner.changed();
        }
    }

    pub fn view(&self) -> PlaybackView {
        let game = &self.media.game;
        let (vocals_gain, instrumental_gain) = game.track_gains();
        PlaybackView {
            is_loading: self.inner.loader.is_loading(),
            has_separate_tracks: game.has_separate_tracks(),
            vocals_gain,
            instrumental_gain,
            backdrop: game.plan().filter(|p| p.background != StaticBackground::None).and_then(|p| p.background_path),
        }
    }

    /// 0–1, before the volume. For a meter.
    pub fn level_rms(&self) -> f64 {
        self.media.game.level_rms()
    }

    /// Sends the pictures of the songs on stage to a window, from now on and for every song.
    pub fn show_on(&self, screen: impl Screen) -> ScreenPass {
        ScreenPass::new(&self.media.game, screen)
    }
}

impl Drop for Playback {
    /// Returns when no player is left.
    fn drop(&mut self) {
        lock(&self.has_video).take();
        self.inner.stage.stop();
        let _ = self.unload();
        self.preview.close();
        let _ = self.media.news.send(News::Closed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Place for Inner {
    fn clear(&self) -> Result<(), Problem> {
        // Does nothing while a song runs.
        self.stage.unload();
        if self.stage.view().state.can_stop() {
            return Err(Problem::passing(text::get("sync.not_while_song", "Not while a song is running")));
        }
        Ok(())
    }

    fn plan(&self, song: &Song) -> Result<MediaPlan, MediaError> {
        plan_for(song, *lock(&self.faders))
    }

    fn ready(&self, song: &Song, number: u64) -> Result<(), Problem> {
        let Some(player) = ChannelSong::new(self.loader.clone(), number) else {
            return Err(Problem::passing("The player is empty"));
        };
        self.stage.load(song.clone(), Arc::new(player)).map_err(Problem::of_the_song)
    }

    /// A USB drive that was pulled looks like a broken file.
    fn explain(&self, problem: Problem, song: &Song) -> Problem {
        let Some(drive) = Some(song).filter(|song| song.usdb_id.is_none()).and_then(|song| (self.missing_drive)(song)) else {
            return problem;
        };
        let reason = text::format("playback.drive_removed", "The drive with this song was removed ({0}).", &[drive.into()]);
        Problem { details: problem.details, ..Problem::passing(reason) }
    }

    fn changed(&self) {
        (self.tell)(PlaybackEvent::Changed);
    }
}

impl Inner {
    fn game_event(&self, event: PlayerEvent) {
        match event {
            PlayerEvent::Ended => self.stage.ended(),
            PlayerEvent::Error(raw) => self.broke_off(&raw),
            PlayerEvent::State(_) => {}
        }
    }

    fn preview_event(&self, event: &PlayerEvent) {
        if let PlayerEvent::Error(raw) = event {
            log::warn!("The preview broke off: {raw}");
        }
        (self.tell)(PlaybackEvent::PreviewChanged);
    }

    /// The file ended early, or YouTube's stream did. While it loads `load` says it.
    fn broke_off(&self, raw: &str) {
        if !self.stage.view().state.can_stop() {
            return;
        }
        self.stage.stop();
        let mut problem = Problem::of_the_player(raw, self.loader.channel.plan().as_ref());
        if let Some(song) = self.loader.song() {
            problem = self.explain(problem, &song);
        }
        let title = text::get("playback.stopped", "Playback stopped");
        (self.tell)(PlaybackEvent::Stopped { title, problem });
    }
}

/// With separate stems both are played and mixed; with one of them alone, that one.
fn plan_for(song: &Song, (vocals_gain, instrumental_gain): (f64, f64)) -> Result<MediaPlan, MediaError> {
    let path = |p: &Option<String>| p.as_deref().filter(|p| !p.is_empty()).map(PathBuf::from);
    let (vocals, instrumental) = (path(&song.vocals_path), path(&song.instrumental_path));
    let media = SongMedia::of(song);
    let has_both = vocals.is_some() && instrumental.is_some();
    let has_other = vocals.is_some() || media.audio_path.is_some() || media.video_path.is_some() || media.youtube_id.is_some();
    let audio_path = if has_other { vocals.or(media.audio_path.clone()) } else { instrumental.clone() };
    let instrumental_path = instrumental.filter(|_| has_both);
    resolve(&SongMedia { audio_path, instrumental_path, vocals_gain, instrumental_gain, ..media }, MAX_HEIGHT)
}

/// Tells the stage when the video is there, so that the displays stop drawing the cover.
struct FirstFrame {
    news: Mutex<std::sync::mpsc::Sender<News>>,
    is_shown: AtomicBool,
}

impl FirstFrame {
    fn set(&self, is_shown: bool) {
        if self.is_shown.swap(is_shown, Ordering::Relaxed) != is_shown {
            // On a thread of ours: the stage may be waiting for the player that calls this.
            let _ = lock(&self.news).send(News::HasVideo(is_shown));
        }
    }
}

impl Screen for FirstFrame {
    fn show(&self, _: &Arc<uk_media::Frame>) {
        self.set(true);
    }

    fn clear(&self) {
        self.set(false);
    }
}
