use std::collections::HashSet;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use uk_core::songs::Song;
use uk_media::{Cancel, MediaChannel, MediaState, SongMedia, resolve};

use super::{Media, Playback, Preview, on_stage};
use crate::lock;

/// How often it looks whether it may play. The countdown of a song is far longer.
const LOOK: Duration = Duration::from_millis(100);

/// Music between the songs: random songs of the library, on the game's speakers and quieter. It is no performance: the
/// stage knows nothing of it.
pub struct Music {
    inner: Arc<Inner>,
    thread: Option<JoinHandle<()>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct MusicView {
    pub is_enabled: bool,
    /// The one that is heard now.
    pub song: Option<MusicSong>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct MusicSong {
    pub id: String,
    pub title: String,
    pub artist: String,
}

/// Silence until it is dropped.
#[must_use = "the music goes on once this is dropped"]
pub struct MusicHold(Arc<Inner>);

type Songs = Box<dyn Fn() -> Vec<Song> + Send + Sync>;

struct Inner {
    channel: Arc<MediaChannel>,
    game: Arc<on_stage::Inner>,
    preview: Arc<Preview>,
    is_measuring: Box<dyn Fn() -> bool + Send + Sync>,
    songs: Songs,
    changed: Box<dyn Fn() + Send + Sync>,
    wishes: Mutex<Wishes>,
    /// A wish is new.
    wake: Condvar,
}

#[derive(Default)]
struct Wishes {
    is_enabled: bool,
    holds: usize,
    skip: bool,
    library_changed: bool,
    closed: bool,
    /// Ends what loads now.
    cancel: Cancel,
    song: Option<MusicSong>,
}

/// The thread's own.
#[derive(Default)]
struct Track {
    current: Option<Song>,
    last_path: Option<String>,
    failed: HashSet<String>,
    /// No song would do. Asked again when the library changes.
    is_library_empty: bool,
}

impl Music {
    /// `is_measuring`: the desk calibrates or tests the sync, which need the speakers for themselves. `songs`: those that may
    /// be played now, without the broken and the hidden ones and those on a drive that is not there. `changed`: ask for the [`view`](Self::view) again; it comes from the music's thread.
    pub fn start(
        media: &Media,
        playback: &Playback,
        is_enabled: bool,
        is_measuring: impl Fn() -> bool + Send + Sync + 'static,
        songs: impl Fn() -> Vec<Song> + Send + Sync + 'static,
        changed: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        let inner = Arc::new(Inner {
            channel: media.music.clone(),
            game: playback.inner.clone(),
            preview: playback.preview().clone(),
            is_measuring: Box::new(is_measuring),
            songs: Box::new(songs),
            changed: Box::new(changed),
            wishes: Mutex::new(Wishes { is_enabled, ..Wishes::default() }),
            wake: Condvar::new(),
        });
        let of_thread = inner.clone();
        let body = move || of_thread.run();
        let thread = thread::Builder::new().name("music".into()).spawn(body).expect("the system has a thread left");
        Self { inner, thread: Some(thread) }
    }

    /// The app keeps it in its settings.
    pub fn set_enabled(&self, is_enabled: bool) {
        self.inner.wish(|wishes| wishes.is_enabled = is_enabled);
        (self.inner.changed)();
    }

    /// Another song, if one is heard.
    pub fn skip(&self) {
        self.inner.wish(|wishes| wishes.skip = true);
    }

    /// Also when a drive or a mark came or went.
    pub fn library_changed(&self) {
        self.inner.wish(|wishes| wishes.library_changed = true);
    }

    /// Silence at once, for example for calibrating: the microphone listens for a tone on the same speakers.
    pub fn hold(&self) -> MusicHold {
        self.inner.wish(|wishes| wishes.holds += 1);
        self.inner.channel.pause();
        MusicHold(self.inner.clone())
    }

    pub fn view(&self) -> MusicView {
        let wishes = lock(&self.inner.wishes);
        MusicView { is_enabled: wishes.is_enabled, song: wishes.song.clone() }
    }
}

impl Drop for MusicHold {
    fn drop(&mut self) {
        self.0.wish(|wishes| wishes.holds -= 1);
    }
}

impl Drop for Music {
    /// Returns when its player has ended.
    fn drop(&mut self) {
        self.inner.wish(|wishes| wishes.closed = true);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Inner {
    fn wish(&self, change: impl FnOnce(&mut Wishes)) {
        let mut wishes = lock(&self.wishes);
        change(&mut wishes);
        if wishes.closed || wishes.holds > 0 || !wishes.is_enabled {
            wishes.cancel.cancel();
        }
        self.wake.notify_one();
    }

    fn run(&self) {
        let mut track = Track::default();
        let mut wishes = lock(&self.wishes);
        while !wishes.closed {
            let (skip, library_changed) = (std::mem::take(&mut wishes.skip), std::mem::take(&mut wishes.library_changed));
            wishes.cancel = Cancel::default();
            drop(wishes);
            self.look(&mut track, skip, library_changed);
            wishes = lock(&self.wishes);
            if !wishes.closed && !wishes.skip && !wishes.library_changed {
                wishes = self.wake.wait_timeout(wishes, LOOK).unwrap_or_else(PoisonError::into_inner).0;
            }
        }
        drop(wishes);
        self.stop(&mut track);
    }

    fn look(&self, track: &mut Track, skip: bool, library_changed: bool) {
        if library_changed {
            track.failed.clear();
            track.is_library_empty = false;
            let path = track.current.as_ref().and_then(path_of);
            if path.is_some() && !(self.songs)().iter().any(|song| path_of(song) == path) {
                self.stop(track);
            }
        }
        if skip || !self.may_play() {
            self.stop(track);
        }
        match self.channel.state() {
            _ if track.current.is_none() => {}
            MediaState::Error => {
                track.failed.extend(track.current.as_ref().and_then(path_of).map(str::to_owned));
                self.stop(track);
            }
            MediaState::Ended | MediaState::Idle => self.stop(track),
            _ => return,
        }
        if self.may_play() && !track.is_library_empty {
            self.start(track);
        }
        // Not between two songs: the page would lose its title and its button for "another one" for a moment, with the focus.
        if track.current.is_none() && lock(&self.wishes).song.is_some() {
            self.show(None);
        }
    }

    fn may_play(&self) -> bool {
        let is_wished = {
            let wishes = lock(&self.wishes);
            wishes.is_enabled && wishes.holds == 0 && !wishes.closed
        };
        is_wished
            && self.game.stage.view().state.can_play_background_music()
            && !self.preview.is_heard()
            && !(self.is_measuring)()
    }

    fn start(&self, track: &mut Track) {
        let mut songs = (self.songs)();
        songs.retain(|song| song.usdb_id.is_none() && path_of(song).is_some_and(|path| !track.failed.contains(path)));
        let game_song = self.game.loader.song();
        let not_last = |song: &&Song| path_of(song) != track.last_path.as_deref();
        let not_the_games = |song: &&Song| game_song.as_ref().is_none_or(|game| path_of(song) != path_of(game));
        let best = any(songs.iter().filter(not_last).filter(not_the_games));
        let Some(song) = best.or_else(|| any(songs.iter().filter(not_last))).or_else(|| any(songs.iter())).cloned() else {
            track.is_library_empty = true;
            return;
        };
        let path = path_of(&song).unwrap_or_default().to_owned();
        let cancel = lock(&self.wishes).cancel.clone();
        // Some songs of the library have their sound in the video only. The picture is not wanted.
        let plan = resolve(&SongMedia { audio_path: Some(path.clone().into()), ..SongMedia::default() }, 0);
        match plan.and_then(|plan| self.channel.load(plan, &cancel)) {
            Ok(()) if self.may_play() => {
                self.channel.play();
                // Held in this moment: that paused it before it played.
                if !self.may_play() {
                    self.channel.unload();
                    return;
                }
                track.last_path = Some(path);
                self.show(Some(&song));
                track.current = Some(song);
            }
            Ok(()) => self.channel.unload(),
            Err(error) => {
                if !cancel.is_cancelled() {
                    log::warn!("No music from {path}: {error}");
                    track.failed.insert(path);
                }
                self.channel.unload();
            }
        }
    }

    fn stop(&self, track: &mut Track) {
        if track.current.take().is_some() {
            self.channel.unload();
        }
    }

    fn show(&self, song: Option<&Song>) {
        let song = song.map(|song| MusicSong { id: song.id.clone(), title: song.title.clone(), artist: song.artist.clone() });
        lock(&self.wishes).song = song;
        (self.changed)();
    }
}

fn path_of(song: &Song) -> Option<&str> {
    song.audio_path.as_deref().or(song.video_path.as_deref()).filter(|path| !path.is_empty())
}

fn any<'a>(songs: impl Iterator<Item = &'a Song>) -> Option<&'a Song> {
    let songs: Vec<_> = songs.collect();
    let random = RandomState::new().build_hasher().finish();
    let index = random.checked_rem(songs.len() as u64)?;
    songs.get(index as usize).copied()
}
