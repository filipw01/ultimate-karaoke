use std::sync::{Arc, Mutex};

use uk_core::songs::Song;
use uk_media::{Cancel, MediaChannel, MediaError, MediaPlan};

use super::Problem;
use crate::lock;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    Failed(Problem),
    /// The host stopped it, or chose another song meanwhile. Nothing to tell.
    Cancelled,
}

impl From<Problem> for LoadError {
    fn from(problem: Problem) -> Self {
        Self::Failed(problem)
    }
}

/// Who plays the songs of a channel.
pub(super) trait Place {
    /// The old song goes, or it is in the way.
    fn clear(&self) -> Result<(), Problem> {
        Ok(())
    }

    fn plan(&self, song: &Song) -> Result<MediaPlan, MediaError>;

    /// The song is ready to play. On an error it goes again.
    fn ready(&self, song: &Song, number: u64) -> Result<(), Problem>;

    /// What to tell when this song failed.
    fn explain(&self, problem: Problem, _song: &Song) -> Problem {
        problem
    }

    /// What is loaded or loading is another.
    fn changed(&self);
}

/// Loads songs into a channel. The newest wish wins: it ends the load before it.
pub(super) struct Loader {
    pub channel: Arc<MediaChannel>,
    /// Held by whoever changes what the channel plays: the number of the song in it.
    turn: Mutex<u64>,
    now: Mutex<Now>,
}

#[derive(Default)]
struct Now {
    song: Option<Song>,
    run: Option<Run>,
}

/// The player is getting ready.
struct Run {
    cancel: Cancel,
    /// Not the same song once more.
    is_load: bool,
}

impl Loader {
    pub fn new(channel: Arc<MediaChannel>) -> Self {
        Self { channel, turn: Mutex::default(), now: Mutex::default() }
    }

    /// The one that plays, or loads if it was told by then.
    pub fn song(&self) -> Option<Song> {
        lock(&self.now).song.clone()
    }

    pub fn is_loading(&self) -> bool {
        lock(&self.now).run.as_ref().is_some_and(|run| run.is_load)
    }

    pub fn cancel_load(&self) {
        if let Some(run) = lock(&self.now).run.as_ref().filter(|run| run.is_load) {
            run.cancel.cancel();
        }
    }

    /// `shown`: what to call the song until `resolve` has made one of it that can be played, which can take as long as a
    /// server needs. After a failure the channel is empty.
    pub fn load(
        &self,
        place: &dyn Place,
        shown: Option<Song>,
        resolve: impl FnOnce() -> Result<Song, Problem>,
    ) -> Result<(), LoadError> {
        let cancel = Cancel::default();
        if let Some(before) = lock(&self.now).run.replace(Run { cancel: cancel.clone(), is_load: true }) {
            before.cancel.cancel();
        }
        let begun = self.begin(place, &cancel, shown);
        let is_cleared = begun.is_ok();
        if is_cleared {
            place.changed();
        }
        let result = begun.and_then(|()| self.fill(place, &cancel, resolve)).map_err(|error| {
            // What broke because it was given up is no failure.
            if cancel.is_cancelled() { LoadError::Cancelled } else { error }
        });
        {
            let mut now = lock(&self.now);
            // Not if there is a newer one: then this is about that.
            if now.run.take_if(|run| run.cancel.is_same(&cancel)).is_some() && is_cleared && result.is_err() {
                now.song = None;
            }
        }
        place.changed();
        result
    }

    fn begin(&self, place: &dyn Place, cancel: &Cancel, shown: Option<Song>) -> Result<(), LoadError> {
        let mut turn = lock(&self.turn);
        check(cancel)?;
        place.clear()?;
        *turn += 1;
        self.channel.unload();
        lock(&self.now).song = shown;
        Ok(())
    }

    fn fill(&self, place: &dyn Place, cancel: &Cancel, resolve: impl FnOnce() -> Result<Song, Problem>) -> Result<(), LoadError> {
        let song = resolve()?;
        let turn = lock(&self.turn);
        check(cancel)?;
        let failed = |error, plan| match error {
            MediaError::Cancelled => LoadError::Cancelled,
            MediaError::Failed(raw) => place.explain(Problem::of_the_player(&raw, plan), &song).into(),
        };
        let plan = place.plan(&song).map_err(|error| failed(error, None))?;
        let ready = self.channel.load(plan.clone(), cancel).map_err(|error| failed(error, Some(&plan))).and_then(|()| {
            check(cancel)?;
            lock(&self.now).song = Some(song.clone());
            Ok(place.ready(&song, *turn)?)
        });
        if ready.is_err() {
            self.channel.unload();
        }
        ready
    }

    /// Ends a load and empties the channel. Waits until its players have ended.
    pub fn unload(&self, place: &dyn Place) -> Result<(), Problem> {
        self.cancel_load();
        let emptied = {
            let mut turn = lock(&self.turn);
            place.clear().map(|()| {
                *turn += 1;
                self.channel.unload();
                lock(&self.now).song = None;
            })
        };
        place.changed();
        emptied
    }

    /// Loads the file of song `number` once more, if it still is the one in the channel.
    pub fn load_again(&self, number: u64) -> Result<(), LoadError> {
        let turn = lock(&self.turn);
        let cancel = Cancel::default();
        {
            let mut now = lock(&self.now);
            // Another song waits for its turn already.
            if *turn != number || now.run.is_some() {
                return Err(LoadError::Cancelled);
            }
            now.run = Some(Run { cancel: cancel.clone(), is_load: false });
        }
        let loaded = self.channel.plan().ok_or(MediaError::Cancelled).and_then(|plan| {
            // With the faders as they are now.
            let (vocals_gain, instrumental_gain) = self.channel.track_gains();
            let plan = MediaPlan { vocals_gain, instrumental_gain, ..plan };
            self.channel.load(plan, &cancel)
        });
        lock(&self.now).run.take_if(|run| run.cancel.is_same(&cancel));
        loaded.map_err(|error| match error {
            MediaError::Cancelled => LoadError::Cancelled,
            MediaError::Failed(raw) => Problem::of_the_player(&raw, self.channel.plan().as_ref()).into(),
        })
    }
}

fn check(cancel: &Cancel) -> Result<(), LoadError> {
    if cancel.is_cancelled() { Err(LoadError::Cancelled) } else { Ok(()) }
}
