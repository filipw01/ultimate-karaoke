//! The TV between the songs (docs/ui, tv-microphones.html, second screen): the next song waits for its start with its
//! picture running behind the page, silent (uk-media's picture ahead), and the page hears when the picture is there, so it
//! can fade its own ground out, or that there is none, so it stops waiting.

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::AppHandle;
use tauri_specta::Event;
use uk_media::{MediaChannel, PictureState};

use crate::commands::{Answer, away};
use crate::desktop::send;
use crate::sound::sound;

/// The loaded song's picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub enum Picture {
    /// No song, or its picture is on its way.
    Waiting,
    /// Its first frame is out: it is behind the page from now on.
    Shown,
    /// The song has none, or it could not be opened.
    None,
}

impl From<PictureState> for Picture {
    fn from(state: PictureState) -> Self {
        match state {
            PictureState::Waiting => Self::Waiting,
            PictureState::Shown => Self::Shown,
            PictureState::None => Self::None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type, Event)]
pub struct PictureChanged(pub Picture);

/// What a phone asked of the song that runs, done as the pause screen does it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub enum TvAction {
    Settings,
    /// From its first note.
    Restart,
    /// Its scores are not shown; the TV goes on with what comes next.
    Skip,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type, Event)]
pub struct PhoneAsked(pub TvAction);

/// Once, when the sound is there.
pub fn tell_pictures(app: &AppHandle, game: &MediaChannel) {
    let app = app.clone();
    game.on_picture(move |state| send(&app, PictureChanged(state.into())));
}

/// While the TV shows the time between songs, the loaded song's picture runs ahead from where the song begins; Play
/// takes it back there. Off elsewhere: the card and the preview show the first frame as before. The answer is the picture
/// now; what changes later comes as [`PictureChanged`].
#[tauri::command]
pub async fn picture_ahead(app: AppHandle, ahead: bool) -> Answer<Picture> {
    away(app, move |app, _| {
        let sound = sound(app)?;
        sound.media.game.set_picture_ahead(ahead);
        Ok(sound.media.game.picture().into())
    })
    .await?
}

/// The microphones stay open between songs on the pages that hear who holds one or show what each hears; closed on the others.
#[tauri::command]
pub async fn listen_between_songs(app: AppHandle, on: bool) -> Answer<()> {
    away(app, move |app, _| {
        sound(app)?.show.desk.set_listening(on);
        Ok(())
    })
    .await?
}
