//! The guests' songbook and the DJ's phone: what they see of the library, the queue and the stage, and what a tap does. The
//! server, its settings and which tap counts when are `uk-songbook`'s and `uk-app`'s.

// One line for each command, most of which answer nothing
#![allow(clippy::unit_arg)]

use std::path::Path;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager};
use tauri_specta::Event;
use uk_app::history::History;
use uk_app::playback::MusicView;
use uk_app::ports::{Channel, Microphones as _};
use uk_app::ratings::Ratings;
use uk_app::songbook::{Background, Marks, PartyHost, PartyView, SongbookNews, SongbookService};
use uk_core::songbook::QueueView;
use uk_media::youtube::YouTubeResolver;
use uk_core::players::EveningSingers;
use uk_core::songs::Song;
use uk_songbook::{
    BackgroundAction, DjCommand, DjPlayer, DjRefused, DjState, DjTime, GameCommand, GameSwitches, MicCommand, MicRefused, MicsNow, QueueAdd, QueueRefused,
    RequestDesk, SingerChange, SingerRefused,
};
use uk_store::{Library, SidecarLocator};

use crate::commands::Answer;
use crate::desktop::{Desktop, lock, send, send_notice};
use crate::game;
use crate::history::tell_sessions;
use crate::party::{LoadFrom, Voices, Who};
use crate::sound::{set_music, sound};
use crate::stage::LoadAnswer;

pub struct GuestHost {
    app: AppHandle,
}

impl GuestHost {
    fn desktop(&self) -> &Desktop {
        self.app.state::<Desktop>().inner()
    }

    /// Away from the server's tasks: a song may take seconds to load.
    async fn away<T: Send + 'static>(
        &self,
        work: impl FnOnce(&AppHandle, &Desktop) -> Answer<T> + Send + 'static,
    ) -> Result<T, DjRefused> {
        crate::commands::away(self.app.clone(), work).await.and_then(|answer| answer).map_err(DjRefused::said)
    }
}

/// The phone names an entry of the queue by its number.
fn entry(id: &str) -> Answer<u32> {
    id.parse().map_err(|_| crate::party::gone())
}

impl PartyHost for GuestHost {
    fn library(&self) -> &impl uk_app::songbook::SongLibrary {
        let library: &Library = &self.desktop().library;
        library
    }

    fn marks(&self) -> Marks {
        let desktop = self.desktop();
        let marks = desktop.marks();
        let ids = |is: fn(&crate::desktop::Mark) -> bool| marks.iter().filter(|m| is(m)).map(|m| m.song_id.clone()).collect();
        Marks {
            broken: ids(|mark| mark.broken),
            blacklisted: ids(|mark| mark.blacklisted),
            failed: desktop.failures.of(&desktop.library.songs()).into_iter().map(|failure| failure.song_id).collect(),
        }
    }

    fn look<T>(&self, look: impl FnOnce(&PartyView) -> T) -> T {
        lock(&self.desktop().party).view(look)
    }

    fn change_requests<T>(&self, change: impl FnOnce(&mut RequestDesk, QueueView) -> T) -> T {
        let mut answer = None;
        let told = self.desktop().change_party(&self.app, |party| {
            answer = Some(party.with_view(change));
            Ok(())
        });
        if let Err(e) = told {
            log::warn!("The guests' requests could not be saved: {e}");
        }
        answer.expect("the party was asked")
    }

    fn tv_controls_visible(&self) -> Option<bool> {
        *lock(&self.desktop().tv_controls)
    }

    async fn room(&self,request:uk_songbook::room::Request)->Result<Vec<uk_songbook::room::Section>,uk_songbook::room::Refused>{
        crate::commands::away(self.app.clone(),move|app,desktop|crate::room::request(app,desktop,request)).await.map_err(|_|uk_songbook::room::Refused::Failed)?
    }

    fn difficulty(&self) -> uk_core::game::Difficulty {
        lock(&self.desktop().party).defaults.difficulty
    }

    fn evening(&self) -> EveningSingers {
        lock(&self.desktop().party).evening().clone()
    }

    fn change_singers(&self, change: SingerChange) -> Result<String, SingerRefused> {
        let mut answer = Err(SingerRefused::Later);
        let told = self.desktop().change_party(&self.app, |party| {
            answer = party.change_singers(change);
            Ok(())
        });
        if let Err(e) = told {
            log::warn!("Tonight's singers: {e}");
        }
        answer
    }

    fn add_to_queue(&self, song: Song, add: QueueAdd) -> Result<(), QueueRefused> {
        let mut answer = Err(QueueRefused::Later);
        let told = self.desktop().change_party(&self.app, |party| {
            answer = party.add_from_phone(song, &add);
            Ok(())
        });
        if let Err(e) = told {
            log::warn!("The queue could not be saved: {e}");
        }
        answer
    }

    fn queue_singers(&self) -> std::collections::HashMap<String, Vec<uk_core::players::NextSinger>> {
        lock(&self.desktop().party).queue_singers()
    }

    fn game_switches(&self) -> GameSwitches {
        let Ok(sound) = sound(&self.app) else { return GameSwitches::default() };
        let hidden = sound.show.stage.hidden();
        // "Everything": the singers' speakers, where the songs, the music between them and the voices play
        let volume = sound.show.desk.view().output.game.gain;
        GameSwitches { notes_hidden: hidden.notes, points_hidden: hidden.points, volume, keep: sound.show.stage.keep() }
    }

    /// Hiding is the game's. Restart and skip the page does, as its pause screen does: stop, then play again or go back to
    /// the TV.
    async fn game_command(&self, command: GameCommand) -> Result<(), DjRefused> {
        let stage = || sound(&self.app).map(|sound| sound.show.stage.clone()).map_err(DjRefused::said);
        let action = match command {
            GameCommand::Keep(on) => return Ok(stage()?.set_keep(on)),
            GameCommand::HideNotes(hide) => return Ok(stage()?.set_hide_notes(hide)),
            GameCommand::HidePoints(hide) => return Ok(stage()?.set_hide_points(hide)),
            GameCommand::SetVolume(volume) => {
                let desk = sound(&self.app).map(|sound| sound.show.desk.clone()).map_err(DjRefused::said)?;
                return desk.set_volume(Channel::Game, volume.clamp(0.0, 1.0)).map_err(DjRefused::said);
            }
            GameCommand::Restart => crate::tv::TvAction::Restart,
            GameCommand::SkipSong => crate::tv::TvAction::Skip,
            _ => return Err(DjRefused::later()),
        };
        let runs = sound(&self.app).is_ok_and(|sound| sound.show.stage.view().state.can_stop());
        if !runs {
            return Err(DjRefused::new("sofa.no_song_runs", "No song is running."));
        }
        send(&self.app, crate::tv::PhoneAsked(action));
        Ok(())
    }

    fn microphones(&self) -> MicsNow {
        lock(&self.desktop().party).microphones()
    }

    fn mic_command(&self, command: MicCommand) -> Result<(), MicRefused> {
        let mut answer = Err(MicRefused::Later);
        let told = self.desktop().change_party(&self.app, |party| {
            answer = party.mic_command(command);
            Ok(())
        });
        if let Err(e) = told {
            log::warn!("The microphones: {e}");
        }
        answer
    }

    fn controls(&self) -> DjState {
        let desktop = self.desktop();
        let Ok(sound) = sound(&self.app) else { return DjState::default() };
        let (stage, playback, audio) = (sound.show.stage.view(), sound.playback.view(), sound.show.desk.view());
        let party = lock(&desktop.party);
        let state = stage.state;
        let song = party.on_stage();
        let is_there = song.is_some() && !stage.busy;
        let singers = party.next_singers();
        let is_duet = party.is_duet_open().is_some();
        let voice = |id: i32| singers.iter().find(|s| s.player_id == id).map(|s| s.voice.max(0)).unwrap_or(-2);
        let configured = sound.show.desk.players();
        let singer_name = |id: i32| configured.iter().find(|player| player.id == id)?.singer_name.clone();
        let players = audio.input.players.iter().filter(|player| player.active && player.mic.is_some()).map(|player| DjPlayer {
            id: player.id,
            name: player.name.clone(),
            selected: singers.iter().any(|s| s.player_id == player.id),
            mix_gain: player.mix_gain,
            muted: player.mix_muted,
            voice: is_duet.then(|| voice(player.id)),
            difficulty: player.difficulty,
            singer_name: singer_name(player.id),
        });
        DjState {
            playback: state,
            title: song.map(|song| song.title.clone()),
            artist: song.map(|song| song.artist.clone()),
            is_duet,
            lyrics_hiding: stage.lyrics_hiding,
            is_speed_round: stage.speed_round,
            time: stage.position.filter(|_| state.can_skip()).map(|at| DjTime {
                position_sec: at.clock_sec,
                start_sec: at.timeline.start_sec,
                end_sec: at.timeline.end_sec,
                playing: at.running,
                can_skip_to_lyrics: stage.can_skip_to_lyrics,
            }),
            has_track_mix: playback.has_separate_tracks,
            vocals_gain: playback.vocals_gain,
            instrumental_gain: playback.instrumental_gain,
            can_load: !state.can_stop(),
            can_play: is_there && state.can_play(),
            can_pause: state.can_pause(),
            can_resume: state.can_resume(),
            can_stop: state.can_stop(),
            can_home: state.can_home(),
            can_preview: is_there && state.can_get_ready(),
            can_cancel_load: playback.is_loading,
            can_manage_song_setup: !playback.is_loading && !state.can_stop(),
            speed: stage.speed,
            game_gain: audio.output.game.gain,
            players: players.collect(),
            // The queue, the requests and the music are filled in by whoever asks
            ..DjState::default()
        }
    }

    async fn run(&self, command: DjCommand) -> Result<(), DjRefused> {
        game::party_acted(&self.app);
        self.away(move |app, desktop| run(app, desktop, command)).await
    }

    fn background(&self) -> Background {
        let Ok(sound) = sound(&self.app) else { return Background::default() };
        let MusicView { is_enabled, song } = sound.music.view();
        Background { track: song.map(|song| format!("{} – {}", song.artist, song.title)), enabled: is_enabled }
    }

    fn change_background(&self, action: BackgroundAction) {
        let Ok(sound) = sound(&self.app) else { return };
        if action == BackgroundAction::Skip {
            return sound.music.skip();
        }
        if let Err(e) = set_music(self.desktop(), &sound, action == BackgroundAction::Enable) {
            log::warn!("The background music's switch could not be saved: {e}");
        }
    }

    fn ratings(&self) -> &Ratings {
        &self.desktop().books.ratings
    }

    fn rated(&self) {
        send(&self.app, self.desktop().numbers());
    }

    fn history(&self) -> &History {
        &self.desktop().books.history
    }

    fn youtube(&self) -> Option<YouTubeResolver> {
        Some(sound(&self.app).ok()?.youtube)
    }

    async fn usdb_text(&self, usdb_id: i32, mtime: Option<i64>) -> Option<String> {
        self.away(move |_, desktop| desktop.usdb.song_text(usdb_id, mtime)).await.ok()
    }
}

/// What the DJ tapped. The moment has been checked.
fn run(app: &AppHandle, desktop: &Desktop, command: DjCommand) -> Answer<()> {
    let sound = sound(app)?;
    let (stage, desk) = (&sound.show.stage, &sound.show.desk);
    let load = |from, confirmed| match desktop.load(app, &from, confirmed)? {
        LoadAnswer::Loaded | LoadAnswer::Cancelled => Ok(()),
        LoadAnswer::Failed(why) | LoadAnswer::Blacklisted(why) => Err(why),
    };
    match command {
        DjCommand::Load { song_id } => load(LoadFrom::Library(song_id), false),
        DjCommand::LoadQueued { song_id, confirm_blacklisted } => load(LoadFrom::Queue(entry(&song_id)?), confirm_blacklisted),
        DjCommand::LoadRequest { request_id } => load(LoadFrom::Request(request_id), false),
        DjCommand::Queue { song_id } => {
            let song = desktop.song(&song_id).ok_or_else(crate::party::gone)?;
            desktop.change_party(app, |party| Ok(party.enqueue(song, None)))
        }
        DjCommand::AcceptRequest { request_id } => {
            desktop.change_party(app, |party| party.accept(&request_id, |id| desktop.song(id)))
        }
        DjCommand::RemoveFromQueue { song_id } => {
            let id = entry(&song_id)?;
            desktop.change_party(app, |party| Ok(party.remove(id)))
        }
        DjCommand::MoveUp { song_id } => {
            let id = entry(&song_id)?;
            desktop.change_party(app, |party| Ok(party.move_by(id, -1)))
        }
        DjCommand::MoveDown { song_id } => {
            let id = entry(&song_id)?;
            desktop.change_party(app, |party| Ok(party.move_by(id, 1)))
        }
        DjCommand::ClearQueue => desktop.change_party(app, |party| Ok(party.clear())),
        DjCommand::SetPlayers(players) => desktop.change_party(app, |party| party.set_next_singers(players)),
        DjCommand::SetDuetVoices(choice) => {
            let voices = Voices { voice1: choice.voice1_player_ids, voice2: choice.voice2_player_ids };
            desktop.change_party(app, |party| party.set_who(None, Who { players: Vec::new(), voices: Some(voices) }))
        }
        DjCommand::SetSpeed(speed) => Ok(stage.set_speed(speed)),
        DjCommand::SetLyricsHiding(hiding) => Ok(stage.set_lyrics_hiding(hiding)),
        DjCommand::SetSpeedRound(on) => Ok(stage.set_speed_round(on)),
        DjCommand::SetGameGain(gain) => desk.set_volume(Channel::Game, gain),
        DjCommand::SetVocalsGain(gain) => Ok(sound.playback.set_track_gains(gain, sound.playback.view().instrumental_gain)),
        DjCommand::SetInstrumentalGain(gain) => Ok(sound.playback.set_track_gains(sound.playback.view().vocals_gain, gain)),
        DjCommand::SetMicGain { player_id, gain } => desk.set_mix_gain(player_id, gain),
        DjCommand::SetMicMuted { player_id, muted } => desk.set_mix_muted(player_id, muted),
        DjCommand::SetDifficulty { player_id, difficulty } => desk.set_difficulty(player_id, difficulty),
        DjCommand::Play => {
            // The phone shows who sings what beside the button
            desktop.change_party(app, |party| Ok(party.agree()))?;
            Ok(stage.play())
        }
        DjCommand::Pause => Ok(stage.pause()),
        DjCommand::Resume => Ok(stage.resume()),
        DjCommand::Stop => Ok(stage.stop()),
        DjCommand::SkipForward => Ok(_ = stage.skip_forward()),
        DjCommand::SkipToLyrics => Ok(_ = stage.skip_to_lyrics()),
        DjCommand::SkipTo(sec) => Ok(_ = stage.skip_to(sec)),
        DjCommand::CancelLoad => {
            sound.playback.cancel_load();
            desktop.change_party(app, |party| Ok(party.cancel_loading()))
        }
        DjCommand::Home => Ok(stage.home()),
        DjCommand::Preview => Ok(stage.get_ready()),
        DjCommand::StartSession { name } => {
            desktop.books.history.start_session(&name)?;
            Ok(tell_sessions(app, desktop, &sound))
        }
        DjCommand::EndSession => {
            desktop.books.history.end_session()?;
            Ok(tell_sessions(app, desktop, &sound))
        }
        DjCommand::SetSingerName { player_id, name } => {
            desk.set_singer_name(player_id, &name)?;
            Ok(tell_sessions(app, desktop, &sound))
        }
        // Settled before they get here
        DjCommand::LoadNext { .. } | DjCommand::DismissRequest { .. } => Ok(()),
    }
}

// --- For the DJ's panel ---

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SongbookStatus {
    pub is_running: bool,
    pub port: u16,
    pub pin_enabled: bool,
    pub pin: String,
    pub auto_start: bool,
    pub requests_open: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type, Event)]
pub struct SongbookChanged {
    pub status: SongbookStatus,
    /// This computer on every network it is in.
    pub urls: Vec<String>,
    /// The squares of the code, with the white edge. None: no guest can open it now.
    pub qr: Option<Vec<Vec<bool>>>,
    /// What the code says.
    pub url: Option<String>,
}

pub type Service = SongbookService<GuestHost>;

fn look(service: &Service) -> SongbookChanged {
    let songbook = service.songbook();
    let status = songbook.status();
    let code = service.code();
    SongbookChanged {
        status: SongbookStatus {
            is_running: status.is_running,
            port: status.port,
            pin_enabled: status.pin_enabled,
            pin: status.pin,
            auto_start: status.auto_start,
            requests_open: status.requests_open,
            error: status.error,
        },
        urls: songbook.urls(),
        url: code.as_ref().and_then(|_| songbook.guest_url()),
        qr: code.map(|code| code.qr),
    }
}

/// Once, when the library and the sound are there. `languages`: a folder of ours for the phones' texts.
pub fn start(app: &AppHandle, languages: &Path, may_start: bool) {
    let desktop = app.state::<Desktop>();
    if let Err(e) = crate::texts::write_for_phones(languages) {
        log::warn!("The phones' texts could not be written: {e}");
    }
    let (host, of_news) = (Arc::new(GuestHost { app: app.clone() }), app.clone());
    let sidecars = SidecarLocator::new(&desktop.paths);
    let previews = desktop.paths.cache.join("previews");
    let service = Service::new(host, desktop.store.clone(), sidecars, languages, previews, move |news| tell(&of_news, news));
    app.manage(service);
    if may_start {
        let app = app.clone();
        tauri::async_runtime::spawn(async move { app.state::<Service>().auto_start().await });
    }
}

fn tell(app: &AppHandle, news: SongbookNews) {
    match news {
        SongbookNews::Changed => {
            let Some(service) = app.try_state::<Service>() else { return };
            if let Ok(sound) = sound(app) {
                sound.show.stage.set_songbook(service.code());
            }
            send(app, look(&service));
        }
        SongbookNews::NewRequest(notice) => send_notice(app, notice),
    }
}

/// Before the app ends.
pub fn stop(app: &AppHandle) {
    if let Some(service) = app.try_state::<Service>() {
        tauri::async_runtime::block_on(service.stop());
    }
}

/// Songs or sources are other ones.
pub fn library_changed(app: &AppHandle) {
    if let Some(service) = app.try_state::<Service>() {
        service.library_changed();
    }
}

pub fn marks_changed(app: &AppHandle) {
    if let Some(service) = app.try_state::<Service>() {
        service.marks_changed();
    }
}

#[tauri::command]
pub fn songbook(app: AppHandle) -> Option<SongbookChanged> {
    app.try_state::<Service>().map(|service| look(&service))
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Type)]
pub enum SongbookSwitch {
    Running,
    Pin,
    Requests,
    AutoStart,
}

#[tauri::command]
pub async fn switch_songbook(app: AppHandle, switch: SongbookSwitch, on: bool) -> Answer<()> {
    let service = app.try_state::<Service>().ok_or("the songbook is not there yet")?;
    let songbook = service.songbook();
    match (switch, on) {
        (SongbookSwitch::Running, true) => songbook.start().await,
        (SongbookSwitch::Running, false) => songbook.stop().await,
        (SongbookSwitch::Pin, on) => songbook.set_pin_enabled(on),
        (SongbookSwitch::Requests, on) => songbook.set_requests_open(on),
        (SongbookSwitch::AutoStart, on) => songbook.set_auto_start(on),
    }
    Ok(())
}

#[tauri::command]
pub fn new_songbook_pin(app: AppHandle) {
    if let Some(service) = app.try_state::<Service>() {
        service.songbook().regenerate_pin();
    }
}

#[tauri::command]
pub fn report_tv_controls(app: AppHandle, visible: bool) {
    *lock(&app.state::<Desktop>().tv_controls) = Some(visible);
}

/// For the next start.
#[tauri::command]
pub fn set_songbook_port(app: AppHandle, port: u16) {
    if let Some(service) = app.try_state::<Service>() {
        service.songbook().set_port(port);
    }
}
