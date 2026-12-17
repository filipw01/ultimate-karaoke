//! The Game Player card and the preview: what they show, put together from the stage, the playback and the party, and the
//! buttons. What is allowed when is `uk-core`'s.

// One line for each command, most of which answer nothing
#![allow(clippy::unit_arg)]

use std::sync::atomic::{AtomicU32, Ordering};

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::AppHandle;
use tauri_specta::Event;
use uk_app::playback::{LoadError, Preview, PreviewView, Problem};
use uk_core::displays::DisplayId;
use uk_core::localization::text;

use crate::commands::{Answer, away, told};
use crate::desktop::{Desktop, lock, send};
use crate::displays;
use crate::loading::{FailuresChanged, resolve};
use crate::mirrors::{LyricsHiding, PlayButton, PlaybackState};
use crate::sound::{Sound, sound};
use crate::stage::{LoadAnswer, mark};
use crate::youtube::tell_failure;

/// The page adds the song's title, marks and picture, which it has from the party and the library.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlayerCard {
    /// Higher is newer.
    pub revision: u32,
    pub state: PlaybackState,
    /// A song that ran to its end is loaded again before it can be played.
    pub busy: bool,
    pub any_display_open: bool,
    pub is_single_screen: bool,
    /// The video has a picture now.
    pub shows_video: bool,
    pub play_button: PlayButton,
    pub can_play: bool,
    pub can_get_ready: bool,
    pub can_home: bool,
    pub can_stop: bool,
    pub can_skip: bool,
    pub can_skip_to_lyrics: bool,
    /// 3, 2, 1, else 0.
    pub countdown: i32,
    pub speed_drop: i32,
    pub position: Option<Position>,
    pub speed: f64,
    pub speed_round: bool,
    pub lyrics_hiding: LyricsHiding,
    pub tracks: Option<Tracks>,
    pub singers: Vec<StageSinger>,
    pub duet: Option<Duet>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Position {
    pub at_core_sec: f64,
    pub clock_sec: f64,
    pub running: bool,
    pub timeline: Timeline,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Timeline {
    pub start_sec: f64,
    pub end_sec: f64,
}

/// 0 to 1 each.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Type)]
pub struct Tracks {
    pub vocals: f64,
    pub instrumental: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StageSinger {
    pub player_id: i32,
    /// 1 or 2.
    pub display: u8,
    /// −1: both. None: not a duet.
    pub voice: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Duet {
    pub can_assign: bool,
    /// Nobody said yes to these singers yet.
    pub unconfirmed: bool,
    pub voice1: Option<String>,
    pub voice2: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct PlayerCardChanged(pub PlayerCard);

/// The song in the DJ's headphones. Between two messages the position goes on by itself while it plays.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PreviewCard {
    /// Also while it loads.
    pub song: Option<PreviewSong>,
    pub is_loading: bool,
    pub is_playing: bool,
    /// The video has a picture now.
    pub shows_video: bool,
    pub at_core_sec: f64,
    pub position_sec: f64,
    /// 0 while it is not known.
    pub length_sec: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct PreviewSong {
    pub id: String,
    pub title: String,
    pub artist: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct PreviewChanged(pub PreviewCard);

pub fn preview_card(app: &AppHandle, sound: &Sound) -> PreviewCard {
    let preview = sound.playback.preview();
    let PreviewView { is_loading, is_playing, at_core_sec, position_sec, length_sec, .. } = preview.view();
    let song = preview.song().map(|song| PreviewSong { id: song.id, title: song.title, artist: song.artist });
    let shows_video = song.is_some() && displays::shows_video(app, displays::VideoOf::Preview);
    PreviewCard { song, is_loading, is_playing, shows_video, at_core_sec, position_sec, length_sec }
}

static REVISION: AtomicU32 = AtomicU32::new(0);

pub fn card(app: &AppHandle, desktop: &Desktop, sound: &Sound) -> PlayerCard {
    // Before the look: a newer look always has the higher number
    let revision = REVISION.fetch_add(1, Ordering::Relaxed) + 1;
    let (stage, playback) = (sound.show.stage.view(), sound.playback.view());
    let party = lock(&desktop.party);
    let state = stage.state;
    let duet = party.is_duet_open();
    let singers = party.placed().into_iter().map(|placed| StageSinger {
        player_id: placed.singer.player_id,
        display: if placed.display == DisplayId::Beamer1 { 1 } else { 2 },
        voice: duet.map(|_| placed.singer.voice),
    });
    let song = party.on_stage();
    let is_there = song.is_some() && !stage.busy;
    PlayerCard {
        revision,
        state: state.into(),
        busy: stage.busy,
        any_display_open: stage.any_display_open,
        is_single_screen: displays::is_single_screen(app),
        shows_video: song.is_some() && displays::shows_video(app, displays::VideoOf::Game),
        play_button: state.play_button().into(),
        can_play: is_there && state.play_button_enabled(stage.any_display_open),
        can_get_ready: is_there && state.can_get_ready(stage.any_display_open),
        can_home: state.can_home(),
        can_stop: state.can_stop(),
        can_skip: state.can_skip(),
        can_skip_to_lyrics: stage.can_skip_to_lyrics,
        countdown: stage.countdown,
        speed_drop: stage.speed_drop,
        position: stage.position.map(|at| Position {
            at_core_sec: at.at_core_sec,
            clock_sec: at.clock_sec,
            running: at.running,
            timeline: Timeline { start_sec: at.timeline.start_sec, end_sec: at.timeline.end_sec },
        }),
        speed: stage.speed,
        speed_round: stage.speed_round,
        lyrics_hiding: stage.lyrics_hiding.into(),
        tracks: playback
            .has_separate_tracks
            .then_some(Tracks { vocals: playback.vocals_gain, instrumental: playback.instrumental_gain }),
        singers: singers.collect(),
        duet: duet.map(|unconfirmed| Duet {
            can_assign: !state.can_stop(),
            unconfirmed,
            voice1: song.and_then(|song| song.voice1.clone()),
            voice2: song.and_then(|song| song.voice2.clone()),
        }),
    }
}

pub fn tell_card(app: &AppHandle, desktop: &Desktop) {
    if let Ok(sound) = sound(app) {
        send(app, PlayerCardChanged(card(app, desktop, &sound)));
    }
}

/// None: the app runs without sound.
#[tauri::command]
pub async fn player_card(app: AppHandle) -> Answer<Option<PlayerCard>> {
    away(app, |app, desktop| sound(app).ok().map(|sound| card(app, desktop, &sound))).await
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Type)]
pub enum Transport {
    Home,
    GetReady,
    Play,
    Pause,
    Resume,
    Stop,
    SkipForward,
    SkipToLyrics,
}

#[tauri::command]
pub async fn transport(app: AppHandle, action: Transport) -> Answer<()> {
    away(app, move |app, _| {
        let sound = sound(app)?;
        let stage = &sound.show.stage;
        match action {
            Transport::Home => stage.home(),
            Transport::GetReady => stage.get_ready(),
            Transport::Play => stage.play(),
            Transport::Pause => stage.pause(),
            Transport::Resume => stage.resume(),
            Transport::Stop => stage.stop(),
            Transport::SkipForward => _ = stage.skip_forward(),
            Transport::SkipToLyrics => _ = stage.skip_to_lyrics(),
        }
        Ok(())
    })
    .await?
}

/// On the song's clock. Only ahead.
#[tauri::command]
pub async fn skip_to(app: AppHandle, clock_sec: f64) -> Answer<()> {
    away(app, move |app, _| {
        sound(app)?.show.stage.skip_to(clock_sec);
        Ok(())
    })
    .await?
}

#[tauri::command]
pub async fn set_lyrics_hiding(app: AppHandle, hiding: LyricsHiding) -> Answer<()> {
    away(app, move |app, _| Ok(sound(app)?.show.stage.set_lyrics_hiding(hiding.into()))).await?
}

/// The song gets faster and slower by itself.
#[tauri::command]
pub async fn set_speed_round(app: AppHandle, on: bool) -> Answer<()> {
    away(app, move |app, _| Ok(sound(app)?.show.stage.set_speed_round(on))).await?
}

#[tauri::command]
pub async fn set_speed(app: AppHandle, speed: f64) -> Answer<()> {
    away(app, move |app, _| Ok(sound(app)?.show.stage.set_speed(speed))).await?
}

/// 0 to 1 each, for a song with two tracks.
#[tauri::command]
pub async fn set_track_gains(app: AppHandle, vocals: f64, instrumental: f64) -> Answer<()> {
    away(app, move |app, _| Ok(sound(app)?.playback.set_track_gains(vocals, instrumental))).await?
}

/// The DJ has seen who sings which voice.
#[tauri::command]
pub async fn agree_to_singers(app: AppHandle) -> Answer<()> {
    away(app, |app, desktop| desktop.change_party(app, |party| Ok(party.agree()))).await?
}

/// Where the DJ has put the card. Ultrastar DJ keeps the same.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Type)]
pub struct PlayerPlace {
    pub hidden: bool,
    /// None: never moved.
    pub x: Option<f64>,
    pub y: Option<f64>,
}

#[tauri::command]
pub async fn player_place(app: AppHandle) -> Answer<PlayerPlace> {
    away(app, |_, desktop| {
        let document = desktop.document();
        PlayerPlace { hidden: document.now_playing_hidden, x: document.now_playing_x, y: document.now_playing_y }
    })
    .await
}

#[tauri::command]
pub async fn keep_player_place(app: AppHandle, place: PlayerPlace) -> Answer<()> {
    away(app, move |_, desktop| {
        told(desktop.change_document(|document| {
            document.now_playing_hidden = place.hidden;
            document.now_playing_x = place.x;
            document.now_playing_y = place.y;
        }))
    })
    .await?
}

// --- The preview ---

#[tauri::command]
pub async fn preview(app: AppHandle) -> Answer<Option<PreviewCard>> {
    away(app, |app, _| sound(app).ok().map(|sound| preview_card(app, &sound))).await
}

/// Into the DJ's headphones. Waits for the song, as [`crate::stage::load_song`].
#[tauri::command]
pub async fn load_preview(app: AppHandle, song_id: String) -> Answer<LoadAnswer> {
    away(app, move |app, desktop| {
        let sound = sound(app)?;
        let song = desktop.song(&song_id).ok_or("this song is no longer in the library")?;
        let loaded =
            sound.playback.preview().load(&song, || resolve(&song, &desktop.library, &desktop.usdb).map_err(Problem::from));
        Ok(match loaded {
            Ok(()) => {
                if desktop.failures.loaded(&song) {
                    send(app, FailuresChanged);
                }
                LoadAnswer::Loaded
            }
            Err(LoadError::Cancelled) => LoadAnswer::Cancelled,
            Err(LoadError::Failed(problem)) => {
                mark(app, desktop, &song, &problem);
                tell_failure(app, &text::get("preview.cannot_preview", "Song cannot be previewed"), &problem);
                LoadAnswer::Failed(problem.reasons.join("\n"))
            }
        })
    })
    .await?
}

async fn in_preview(app: AppHandle, call: impl FnOnce(&Preview) + Send + 'static) -> Answer<()> {
    away(app, |app, _| Ok(call(sound(app)?.playback.preview()))).await?
}

#[tauri::command]
pub async fn toggle_preview(app: AppHandle) -> Answer<()> {
    in_preview(app, Preview::toggle).await
}

#[tauri::command]
pub async fn seek_preview(app: AppHandle, sec: f64) -> Answer<()> {
    in_preview(app, move |preview| preview.seek(sec)).await
}

#[tauri::command]
pub async fn close_preview(app: AppHandle) -> Answer<()> {
    in_preview(app, Preview::close).await
}
