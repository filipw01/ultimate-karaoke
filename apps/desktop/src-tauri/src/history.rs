//! Singing sessions, the scores kept with them, and what the library shows of them: how often a song was sung and what the
//! guests thought of it. The rules are `uk-core`'s, the books are kept by `uk-app`.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::AppHandle;
use tauri_specta::Event;
use uk_app::Sung;
use uk_app::history::{History, ScoreLinesView, SessionSummaryView, SessionsView};
use uk_app::ports::Microphones as _;
use uk_app::ratings::Ratings;
use uk_core::history::PlayCounts;
use uk_core::localization::text;
use uk_core::songs::{RatingSummaries, RatingSummary, StoreError};
use uk_store::{Database, SqliteSingingHistoryStore, SqliteSongRatingStore, import_ultrastar_dj_history};

use crate::commands::{Answer, away};
use crate::desktop::{Desktop, send, send_notice};
use crate::sound::{Sound, sound};

/// What was sung, and what was thought of it.
pub struct Books {
    pub history: History,
    pub ratings: Ratings,
    database: Arc<Database>,
}

impl Books {
    /// `ultrastar_dj`: on the first start of all, its sessions, scores and ratings come along.
    pub fn open(database: &Arc<Database>, ultrastar_dj: Option<&Path>) -> Result<Self, StoreError> {
        if let Some(dj) = ultrastar_dj {
            match import_ultrastar_dj_history(dj, database) {
                Ok(came) => log::info!("From Ultrastar DJ: {came:?}"),
                Err(e) => log::warn!("Ultrastar DJ's score history could not be taken over: {e}"),
            }
        }
        Ok(Self {
            database: database.clone(),
            history: History::open(SqliteSingingHistoryStore::new(database.clone()))?,
            ratings: Ratings::open(SqliteSongRatingStore::new(database.clone()))?,
        })
    }
}

/// What Ultrastar DJ has and is not here yet. It is seen from the next start on, as its settings are.
pub fn take_over(desktop: &Desktop, ultrastar_dj: &Path) -> Answer<()> {
    let came = import_ultrastar_dj_history(ultrastar_dj, &desktop.books.database).map_err(|e| e.to_string())?;
    log::info!("From Ultrastar DJ: {came:?}");
    Ok(())
}

/// How often each song was sung, and the guests' stars. Songs without any are left out.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type, Event)]
pub struct SongNumbers {
    pub plays: HashMap<String, u32>,
    pub ratings: HashMap<String, GuestRating>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Type)]
pub struct GuestRating {
    /// Phones that rated it.
    pub count: u32,
    /// 1 to 5 stars: how they liked the song.
    pub liked: Option<f64>,
    /// 1 to 5 stars: how well its notes and lyrics fit.
    pub accuracy: Option<f64>,
}

impl SongNumbers {
    fn of(plays: &PlayCounts, ratings: &RatingSummaries) -> Self {
        let rating = |r: &RatingSummary| GuestRating { count: r.count as u32, liked: r.liked, accuracy: r.accuracy };
        Self {
            plays: plays.iter().map(|(id, count)| (id.clone(), *count as u32)).collect(),
            ratings: ratings.iter().map(|(id, summary)| (id.clone(), rating(summary))).collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type, Event)]
pub struct SessionsChanged(pub SessionsView);

impl Desktop {
    pub fn numbers(&self) -> SongNumbers {
        SongNumbers::of(&self.books.history.play_counts(&self.library.songs()), &self.books.ratings.summaries())
    }
}

/// The score screen of a song just opened.
pub fn sung(app: &AppHandle, desktop: &Desktop, sound: &Sound, sung: Sung) {
    let Sung { song, performance } = sung;
    desktop.books.ratings.song_sung(&song, performance.finished);
    if let Some(notice) = desktop.books.history.record_tonight(performance) {
        send_notice(app, notice);
    }
    send(app, desktop.numbers());
    tell_sessions(app, desktop, sound);
}

/// A song starts: an evening nobody sang in for six hours is over, and the song opens the next.
pub fn song_starts(app: &AppHandle, desktop: &Desktop, sound: &Sound) {
    match desktop.books.history.end_idle_evening(chrono::Utc::now()) {
        Ok(true) => tell_sessions(app, desktop, sound),
        Ok(false) => {}
        Err(e) => log::warn!("The last evening could not be ended: {e}"),
    }
}

/// The evening was ended by hand: its summary comes up on the TV and stays until somebody closes it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type, Event)]
pub struct EveningEnded(pub i32);

/// On the TV or from a phone (docs/ui, rule 19). The next song opens another evening. The id of the ended session, its
/// summary is on the TV then; `None`: none was open. Not while a song runs: its score belongs to this evening.
pub fn end_evening(app: &AppHandle, desktop: &Desktop) -> Answer<Option<i64>> {
    let sound = sound(app)?;
    if sound.show.stage.view().state.can_stop() {
        return Err(text::get("session.end_in_song", "End the evening after this song."));
    }
    let ended = desktop.books.history.end_evening(chrono::Utc::now())?;
    if let Some(id) = ended {
        tell_sessions(app, desktop, &sound);
        // The result of the last song would cover the summary.
        sound.show.stage.close_result();
        send(app, EveningEnded(id as i32));
    }
    Ok(ended)
}

/// A session began or ended, or somebody has another name or microphone.
pub fn tell_sessions(app: &AppHandle, desktop: &Desktop, sound: &Sound) {
    let players = sound.show.desk.players();
    let history = &desktop.books.history;
    sound.show.stage.set_tonight(history.standings(&players));
    send(app, SessionsChanged(history.view(&players)));
}

// --- Commands ---

#[tauri::command]
pub async fn song_numbers(app: AppHandle) -> Answer<SongNumbers> {
    away(app, |_, desktop| desktop.numbers()).await
}

/// None: the app runs without sound, so nobody sings.
#[tauri::command]
pub async fn sessions(app: AppHandle) -> Answer<Option<SessionsView>> {
    away(app, |app, desktop| sound(app).ok().map(|sound| desktop.books.history.view(&sound.show.desk.players()))).await
}

#[tauri::command]
pub async fn end_the_evening(app: AppHandle) -> Answer<()> {
    away(app, |app, desktop| end_evening(app, desktop).map(|_| ())).await?
}

/// Blank: "Player 1" again.
#[tauri::command]
pub async fn set_singer_name(app: AppHandle, player_id: i32, name: String) -> Answer<()> {
    change(app, move |_, sound| sound.show.desk.set_singer_name(player_id, &name)).await
}

async fn change<T: Send + 'static>(
    app: AppHandle,
    change: impl FnOnce(&Desktop, &Sound) -> Answer<T> + Send + 'static,
) -> Answer<T> {
    away(app, |app, desktop| {
        let sound = sound(app)?;
        let answer = change(desktop, &sound)?;
        tell_sessions(app, desktop, &sound);
        Ok(answer)
    })
    .await?
}

#[tauri::command]
pub async fn session_summary(app: AppHandle, session_id: i32) -> Answer<SessionSummaryView> {
    away(app, move |_, desktop| desktop.books.history.summary_of(session_id)).await
}

/// None: all songs ever sung.
#[tauri::command]
pub async fn score_lines(app: AppHandle, session_id: Option<i32>) -> Answer<ScoreLinesView> {
    away(app, move |_, desktop| desktop.books.history.score_lines(session_id)).await
}
