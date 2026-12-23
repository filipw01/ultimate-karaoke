//! The score history: every song sung is recorded when its score screen opens, into the evening open at that moment. Ported
//! from Ultrastar DJ's `SingingHistoryService.cs`; what can be read from the history is `uk-core`'s.

use std::sync::{Arc, Mutex};

use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use uk_core::history::{
    Performance, PersonLine, PlayCounts, ScoreLines, SessionSummary, SingerResult, SingerStats, SingingHistoryStore,
    SingingSession, play_counts,
};
use uk_core::players::PlayerConfig;
use uk_core::songs::{Song, StoreError};
use uk_songbook::{PhoneSession, PhoneSessionSinger, PhoneSessionSong, PhoneSessionSummary, PhoneSingerScore};

use crate::{Answer, Notice, Said, lock};

/// Owns the open session: one at a time, kept over a restart.
pub struct History {
    store: Box<dyn SingingHistoryStore>,
    state: Mutex<State>,
}

struct State {
    /// Oldest first, as `sessions`.
    performances: Vec<Performance>,
    sessions: Vec<SingingSession>,
    /// For which songs and how many performances they were counted.
    counted: Option<(Arc<Vec<Song>>, usize, PlayCounts)>,
}

impl State {
    fn open(&self) -> Option<&SingingSession> {
        self.sessions.iter().rev().find(|s| s.is_open())
    }

    fn songs_of(&self, session_id: i64) -> impl Iterator<Item = &Performance> {
        self.performances.iter().filter(move |p| p.session_id == Some(session_id))
    }

    fn view_of(&self, session: &SingingSession) -> SessionView {
        SessionView {
            id: session.id as i32,
            name: session.name.clone(),
            started_at_utc: utc(session.started_at_utc),
            ended_at_utc: session.ended_at_utc.map(utc),
            songs: self.songs_of(session.id).count() as u32,
        }
    }

    fn phone_view_of(&self, session: &SingingSession) -> PhoneSession {
        PhoneSession {
            id: session.id,
            name: session.name.clone(),
            started_at: utc(session.started_at_utc),
            ended_at: session.ended_at_utc.map(utc),
            songs: self.songs_of(session.id).count(),
        }
    }
}

impl History {
    /// An evening left open when nothing was sung for [`SingingSession::EVENING_IDLE`] ends here.
    pub fn open(store: impl SingingHistoryStore + 'static) -> Result<Self, StoreError> {
        Self::open_at(store, Utc::now())
    }

    /// [`open`](Self::open) as at `now`.
    pub fn open_at(store: impl SingingHistoryStore + 'static, now: DateTime<Utc>) -> Result<Self, StoreError> {
        let state = State { performances: store.performances()?, sessions: store.sessions()?, counted: None };
        let history = Self { store: Box::new(store), state: Mutex::new(state) };
        if let Err(e) = history.end_idle_evening(now) {
            log::warn!("The last evening could not be ended: {e}");
        }
        Ok(history)
    }

    /// The first performance with a voice opens an evening: Tonight. One that started after
    /// [`SingingSession::EVENING_IDLE`] without a song opens the next.
    pub fn record_tonight(&self, sung: Performance) -> Option<Notice> {
        let start = self.end_idle_evening(sung.started_at_utc).map(|_| ());
        let start =
            start.and_then(|()| if sung.heard().next().is_some() { self.open_evening(sung.started_at_utc) } else { Ok(()) });
        let failed = self.record(sung);
        failed.or_else(|| {
            start.err().map(|message| Notice::warning(Said::get("session.start_failed", "Could not start the session"), message))
        })
    }

    /// When a song starts, and when the app starts: the open evening ends if nothing was sung for
    /// [`SingingSession::EVENING_IDLE`] before `now`, at the end of its last song. `true`: one ended.
    pub fn end_idle_evening(&self, now: DateTime<Utc>) -> Answer<bool> {
        let mut state = lock(&self.state);
        let Some(open) = state.open() else { return Ok(false) };
        let last = open.last_sung(state.songs_of(open.id));
        if !open.is_over_at(last, now) {
            return Ok(false);
        }
        let id = open.id;
        self.end(&mut state, id, last)?;
        Ok(true)
    }

    /// When the last song of the open evening ended, or the last evening. `None`: there was none.
    pub fn last_evening(&self) -> Option<DateTime<Utc>> {
        let state = lock(&self.state);
        let open = state.open().map(|open| open.last_sung(state.songs_of(open.id)));
        open.or_else(|| state.sessions.iter().filter_map(|s| s.ended_at_utc).max())
    }

    /// An evening is open and not over: something was sung less than [`SingingSession::EVENING_IDLE`] before `now`.
    pub fn is_evening_on(&self, now: DateTime<Utc>) -> bool {
        let state = lock(&self.state);
        state.open().is_some_and(|open| !open.is_over_at(open.last_sung(state.songs_of(open.id)), now))
    }

    /// Somebody ends the evening by hand; the next song opens another. One that was over already (nothing sung for
    /// [`SingingSession::EVENING_IDLE`]) ends at its last song, as it would have by itself. Its id; `None`: none was open.
    pub fn end_evening(&self, now: DateTime<Utc>) -> Answer<Option<i64>> {
        let mut state = lock(&self.state);
        let Some(open) = state.open() else { return Ok(None) };
        let last = open.last_sung(state.songs_of(open.id));
        let at = if open.is_over_at(last, now) { last } else { now.max(last) };
        let id = open.id;
        self.end(&mut state, id, at)?;
        Ok(Some(id))
    }

    /// A past one with its songs' scores (docs/ui, rule 22): they are in no chart, average or count of plays any more. The
    /// open one can only be ended. `false`: there is no such past session.
    pub fn remove_session(&self, session_id: i32) -> Answer<bool> {
        let mut state = lock(&self.state);
        let id = i64::from(session_id);
        if !self.store.remove_session(id).map_err(|e| e.to_string())? {
            return Ok(false);
        }
        state.sessions.retain(|session| session.id != id);
        state.performances.retain(|sung| sung.session_id != Some(id));
        state.counted = None;
        Ok(true)
    }

    fn end(&self, state: &mut State, id: i64, at: DateTime<Utc>) -> Answer<()> {
        self.store.end_session(id, at).map_err(|e| e.to_string())?;
        if let Some(open) = state.sessions.iter_mut().find(|s| s.id == id) {
            open.ended_at_utc = Some(at);
        }
        Ok(())
    }

    /// The song whose score screen just opened ([`Event::Sung`](crate::Event::Sung)). A notice if it could not be saved: then it is kept until the app closes.
    pub fn record(&self, sung: Performance) -> Option<Notice> {
        let mut state = lock(&self.state);
        let mut sung = Performance { session_id: state.open().map(|s| s.id), ..sung };
        let failed = match self.store.add(&sung) {
            Ok(id) => {
                sung.id = id;
                None
            }
            Err(e) => {
                log::error!("The score of {} could not be saved: {e}", sung.song_id);
                let title = Said::get("session.save_failed", "The score could not be saved");
                Some(Notice::warning(title, e.to_string()))
            }
        };
        state.performances.push(sung);
        failed
    }

    /// Without a name: it is shown as its day. While one is open nothing happens.
    fn open_evening(&self, at: DateTime<Utc>) -> Answer<()> {
        let mut state = lock(&self.state);
        if state.open().is_none() {
            let started = self.store.start_session(None, at).map_err(|e| e.to_string())?;
            state.sessions.push(started);
        }
        Ok(())
    }

    /// The session songs go into now.
    pub fn open_session(&self) -> Option<SessionView> {
        let state = lock(&self.state);
        state.open().map(|session| state.view_of(session))
    }

    /// `players`: the desk's.
    pub fn view(&self, players: &[PlayerConfig]) -> SessionsView {
        let state = lock(&self.state);
        let slot = |p: &PlayerConfig| SingerSlot { player_id: p.id, color: p.color.clone(), name: p.singer_name.clone() };
        SessionsView {
            open: state.open().map(|session| state.view_of(session)),
            past: state.sessions.iter().rev().filter(|s| !s.is_open()).map(|s| state.view_of(s)).collect(),
            has_scores: !state.performances.is_empty(),
            singers: players.iter().filter(|p| p.mic.is_some()).map(slot).collect(),
        }
    }

    /// Only singers heard during the current session belong on the result screen.
    pub fn standings(&self, players: &[PlayerConfig]) -> Vec<uk_core::screens::Standing> {
        let state = lock(&self.state);
        let Some(session) = state.open() else { return Vec::new() };
        uk_core::screens::Standing::ranked(state.songs_of(session.id), players)
    }

    /// Of an open session: the songs so far.
    pub fn summary_of(&self, session_id: i32) -> SessionSummaryView {
        let state = lock(&self.state);
        let songs: Vec<&Performance> = state.songs_of(i64::from(session_id)).collect();
        SessionSummaryView::of(&songs)
    }

    pub(crate) fn open_on_phone(&self) -> Option<PhoneSession> {
        let state = lock(&self.state);
        state.open().map(|session| state.phone_view_of(session))
    }

    /// `None`: there is no such session.
    pub(crate) fn summary_on_phone(&self, session_id: i64) -> Option<PhoneSessionSummary> {
        let state = lock(&self.state);
        let session = state.sessions.iter().find(|session| session.id == session_id)?;
        let SessionSummary { songs, best, singers } = SessionSummary::of(state.songs_of(session_id));
        let score = |s: &SingerResult| PhoneSingerScore {
            voice: s.voice,
            player_id: s.player_id,
            name: s.name.clone(),
            share: s.share(),
            score: s.score,
        };
        let song = |p: &Performance| PhoneSessionSong {
            song_id: p.song_id.clone(),
            title: p.title.clone(),
            artist: p.artist.clone(),
            started_at: utc(p.started_at_utc),
            finished: p.finished,
            counted: p.counts_as_play(),
            sung_sec: p.sung_sec,
            speed: p.speed,
            singers: p.heard().map(score).collect(),
        };
        // The phone says "Player 1" in its own language, so whoever has no name goes as the player alone.
        let last_as = |key: &str| songs.iter().flat_map(|p| p.heard()).filter(|s| s.person_key() == key).last();
        let singer = |stats: &SingerStats| {
            let last = last_as(&stats.person_key)?;
            let (player_id, name) = (last.player_id, last.name.clone());
            Some(PhoneSessionSinger { player_id, name, songs: stats.songs, average: stats.average, best: stats.best })
        };
        let best_song = best.as_ref().map(|best| &songs[best.song_index]);
        Some(PhoneSessionSummary {
            session: state.phone_view_of(session),
            best_title: best_song.map(|song| song.title.clone()),
            best_artist: best_song.map(|song| song.artist.clone()),
            best: best.as_ref().map(|best| score(&best.singer)),
            singers: singers.iter().filter_map(singer).collect(),
            songs: songs.iter().map(song).collect(),
        })
    }

    /// `None`: all songs ever sung.
    pub fn score_lines(&self, session_id: Option<i32>) -> ScoreLinesView {
        let state = lock(&self.state);
        ScoreLinesView::from(match session_id {
            Some(id) => ScoreLines::of(state.songs_of(i64::from(id))),
            None => ScoreLines::of(&state.performances),
        })
    }

    /// The library's Plays column. Counted again only when a song was sung or the songs are others.
    pub fn play_counts(&self, library: &Arc<Vec<Song>>) -> PlayCounts {
        let mut state = lock(&self.state);
        let sung = state.performances.len();
        if let Some((songs, at, counts)) = &state.counted
            && Arc::ptr_eq(songs, library)
            && *at == sung
        {
            return counts.clone();
        }
        let counts = play_counts(&state.performances, library);
        state.counted = Some((library.clone(), sung, counts.clone()));
        counts
    }
}

// --- What the page sees: `packages/sofa/src/sessions-host.ts` ---

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SessionView {
    pub id: i32,
    /// `None`: the day it started is shown.
    pub name: Option<String>,
    pub started_at_utc: String,
    /// `None` while it is open.
    pub ended_at_utc: Option<String>,
    pub songs: u32,
}

/// A player with a microphone: somebody could sing there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SingerSlot {
    pub player_id: i32,
    pub color: String,
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SessionsView {
    pub open: Option<SessionView>,
    /// Ended ones, the latest first.
    pub past: Vec<SessionView>,
    /// Something was sung, in a session or not.
    pub has_scores: bool,
    pub singers: Vec<SingerSlot>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ScorePointView {
    pub song_index: u32,
    pub share: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PersonLineView {
    pub person_key: String,
    pub display_name: String,
    pub points: Vec<ScorePointView>,
    pub average: f64,
    pub best: f64,
    pub latest: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ChartSong {
    pub artist: String,
    pub title: String,
    pub started_at_utc: String,
}

/// [`ScoreLines`], with what its methods say.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ScoreLinesView {
    pub songs: Vec<ChartSong>,
    pub people: Vec<PersonLineView>,
    /// The song index where each evening starts.
    pub evenings: Vec<u32>,
}

/// One of the singers who were heard.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SungScore {
    pub display_name: String,
    pub share: Option<f64>,
    /// The session's best result is this one.
    pub is_best: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SungSong {
    pub artist: String,
    pub title: String,
    pub started_at_utc: String,
    pub sung_sec: f64,
    pub finished: bool,
    pub speed: f64,
    pub counts_as_play: bool,
    pub singers: Vec<SungScore>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BestScore {
    pub display_name: String,
    pub share: f64,
    pub score: i32,
    pub artist: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SingerStatsView {
    pub person_key: String,
    pub display_name: String,
    pub songs: u32,
    pub average: Option<f64>,
    pub best: Option<f64>,
}

/// [`SessionSummary`], with the [`ScoreLines`] of the same songs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SessionSummaryView {
    pub songs: Vec<SungSong>,
    pub best: Option<BestScore>,
    pub singers: Vec<SingerStatsView>,
    pub scores: ScoreLinesView,
}

impl From<ScoreLines> for ScoreLinesView {
    fn from(lines: ScoreLines) -> Self {
        let person = |line: &PersonLine| PersonLineView {
            person_key: line.person_key.clone(),
            display_name: line.display_name.clone(),
            points: line.points.iter().map(|p| ScorePointView { song_index: p.song_index as u32, share: p.share }).collect(),
            average: line.average(),
            best: line.best(),
            latest: line.latest(),
        };
        let song = |p: &Performance| ChartSong {
            artist: p.artist.clone(),
            title: p.title.clone(),
            started_at_utc: utc(p.started_at_utc),
        };
        Self {
            songs: lines.songs.iter().map(song).collect(),
            people: lines.people.iter().map(person).collect(),
            evenings: lines.evenings().into_iter().map(|at| at as u32).collect(),
        }
    }
}

impl SessionSummaryView {
    fn of(songs: &[&Performance]) -> Self {
        let SessionSummary { songs: in_order, best, singers } = SessionSummary::of(songs.iter().copied());
        let song = |(index, p): (usize, &Performance)| {
            let is_best = |id| best.as_ref().is_some_and(|b| b.song_index == index && b.singer.player_id == id);
            let score =
                p.heard().map(|s| SungScore { display_name: s.display_name(), share: s.share(), is_best: is_best(s.player_id) });
            SungSong {
                artist: p.artist.clone(),
                title: p.title.clone(),
                started_at_utc: utc(p.started_at_utc),
                sung_sec: p.sung_sec,
                finished: p.finished,
                speed: p.speed,
                counts_as_play: p.counts_as_play(),
                singers: score.collect(),
            }
        };
        let best_score = best.as_ref().map(|b| BestScore {
            display_name: b.singer.display_name(),
            share: b.singer.share().unwrap_or(0.0),
            score: b.singer.score,
            artist: in_order[b.song_index].artist.clone(),
            title: in_order[b.song_index].title.clone(),
        });
        let stats = singers.into_iter().map(|s| SingerStatsView {
            person_key: s.person_key,
            display_name: s.display_name,
            songs: s.songs as u32,
            average: s.average,
            best: s.best,
        });
        Self {
            songs: in_order.iter().enumerate().map(song).collect(),
            best: best_score,
            singers: stats.collect(),
            scores: ScoreLines::of(&in_order).into(),
        }
    }
}

fn utc(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::AutoSi, true)
}
