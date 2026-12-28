//! The phone page: what they see of the library, the queue and the stage, and what a tap does. The
//! server, its settings and which tap counts when are `uk-songbook`'s and `uk-app`'s.

// One line for each command, most of which answer nothing
#![allow(clippy::unit_arg)]

use std::path::Path;
use std::sync::{Arc, TryLockError};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager};
use tauri_specta::Event;
use uk_app::history::History;
use uk_app::playback::MusicView;
use uk_app::ports::Channel;
use uk_app::ratings::Ratings;
use uk_app::songbook::{Background, Marks, PartyHost, PartyView, SongbookNews, SongbookService, in_song};
use uk_app::stage::StartCancel;
use uk_core::playback::PlaybackState;
use uk_core::players::EveningSingers;
use uk_core::songbook::QueueView;
use uk_core::songs::Song;
use uk_media::youtube::YouTubeResolver;
use uk_songbook::making::{Failure, Reason};
use uk_songbook::{
    BackgroundAction, GameCommand, GameSwitches, MicCommand, MicRefused, MicsNow, OnStageSong, PhoneControls, PhoneLane,
    PhoneMicrophones, PhoneRefused, PhoneStart, PhoneTime, QueueAdd, QueueRefused, RequestDesk, SingerChange, SingerRefused,
};
use uk_store::{Library, SidecarLocator};

use crate::commands::Answer;
use crate::desktop::{Desktop, lock, send, send_notice};
use crate::game;
use crate::making::{Orders, Pace, Tv};
use crate::party::LoadFrom;
use crate::sound::{set_music, sound};
use crate::stage::LoadAnswer;

pub struct GuestHost {
    orders: Arc<Orders>,
    app: AppHandle,
}

impl GuestHost {
    fn desktop(&self) -> &Desktop {
        self.app.state::<Desktop>().inner()
    }

    /// Away from the server's tasks: a song may take seconds to load.
    async fn away<T: Send + 'static>(
        &self,
        work: impl FnOnce(&AppHandle, &Desktop) -> Result<T, PhoneRefused> + Send + 'static,
    ) -> Result<T, PhoneRefused> {
        crate::commands::away(self.app.clone(), work).await.map_err(PhoneRefused::said)?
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

    fn favourites(&self) -> std::collections::HashSet<String> {
        self.desktop().marks().into_iter().filter(|mark| mark.favourite).map(|mark| mark.song_id).collect()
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

    async fn make(&self, request: uk_songbook::making::Make) -> Result<uk_songbook::making::Made, uk_songbook::making::Refused> {
        let orders = self.orders.clone();
        crate::commands::away(self.app.clone(), move |_, _| orders.request(request))
            .await
            .map_err(|said| Failure::new(Reason::Other, Some(said)))?
    }

    async fn room(
        &self,
        request: uk_songbook::room::Request,
    ) -> Result<Vec<uk_songbook::room::Section>, uk_songbook::room::Refused> {
        crate::room::phone(self.app.clone(), request).await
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

    fn add_to_queue(&self, song: Song, add: QueueAdd) -> Result<String, QueueRefused> {
        let mut answer = Err(QueueRefused::Later);
        let told = self.desktop().change_party(&self.app, |party| {
            answer = party.add_from_phone(song, &add).map(|id| id.to_string());
            Ok(())
        });
        if let Err(e) = told {
            log::warn!("The queue could not be saved: {e}");
        }
        answer
    }

    async fn remove_from_queue(&self, id: String) -> bool {
        let Ok(id) = entry(&id) else { return false };
        self.away(move |app, desktop| remove(app, desktop, id).map_err(PhoneRefused::said)).await.unwrap_or_else(|refused| {
            log::warn!("A song could not be taken out of the queue: {}", refused.message);
            false
        })
    }

    fn start(&self) -> Option<PhoneStart> {
        let start = sound(&self.app).ok()?.show.stage.start()?;
        Some(PhoneStart { id: start.id.to_string(), cancel_ms: (start.left_sec * 1000.0) as u32 })
    }

    fn song_ended_at(&self) -> Option<DateTime<Utc>> {
        lock(&self.desktop().party).song_ended_at()
    }

    fn name_queued(&self, id: &str, singers: Vec<uk_core::players::NextSinger>) -> Result<(), QueueRefused> {
        let id = entry(id).map_err(|_| QueueRefused::UnknownSong)?;
        let mut answer = Err(QueueRefused::Later);
        let told = self.desktop().change_party(&self.app, |party| {
            answer = party.name_queued(id, &singers);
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
    async fn run(&self, command: GameCommand) -> Result<(), PhoneRefused> {
        let stage = || sound(&self.app).map(|sound| sound.show.stage.clone()).map_err(PhoneRefused::said);
        let action = match command {
            GameCommand::Keep(on) => return Ok(stage()?.set_keep(on)),
            GameCommand::HideNotes(hide) => return Ok(stage()?.set_hide_notes(hide)),
            GameCommand::HidePoints(hide) => return Ok(stage()?.set_hide_points(hide)),
            GameCommand::SetVolume(volume) => {
                let desk = sound(&self.app).map(|sound| sound.show.desk.clone()).map_err(PhoneRefused::said)?;
                return desk.set_volume(Channel::Game, volume.clamp(0.0, 1.0)).map_err(PhoneRefused::said);
            }
            GameCommand::CloseResult => {
                stage()?.close_result();
                return Ok(());
            }
            GameCommand::SingNow { song_id, confirm_blacklisted } => {
                game::party_acted(&self.app);
                let id = entry(&song_id).map_err(|_| gone())?;
                return self.away(move |app, desktop| sing_now(app, desktop, id, confirm_blacklisted)).await;
            }
            GameCommand::CancelStart { start_id } => {
                let cancelled = match start_id.parse() {
                    Ok(id) => stage()?.cancel_start(id),
                    Err(_) => StartCancel::TooLate,
                };
                return match cancelled {
                    StartCancel::Done => {
                        self.away(|app, desktop| start_taken_back(app, desktop).map_err(PhoneRefused::said)).await
                    }
                    StartCancel::Already => Ok(()),
                    StartCancel::TooLate => Err(PhoneRefused::coded("too_late", "The song has started already.")),
                };
            }
            GameCommand::Load { song_id } => {
                game::party_acted(&self.app);
                return self.away(move |app, desktop| load(app, desktop, &LoadFrom::Library(song_id), false)).await;
            }
            GameCommand::LoadQueued { song_id, confirm_blacklisted } => {
                game::party_acted(&self.app);
                let id = entry(&song_id).map_err(PhoneRefused::said)?;
                return self.away(move |app, desktop| load(app, desktop, &LoadFrom::Queue(id), confirm_blacklisted)).await;
            }
            GameCommand::Restart => crate::tv::TvAction::Restart,
            GameCommand::SkipSong => crate::tv::TvAction::Skip,
            other => {
                game::party_acted(&self.app);
                return self.away(move |app, desktop| run(app, desktop, other).map_err(PhoneRefused::said)).await;
            }
        };
        let runs = sound(&self.app).is_ok_and(|sound| sound.show.stage.view().state.can_stop());
        if !runs {
            return Err(PhoneRefused::new("sofa.no_song_runs", "No song is running."));
        }
        send(&self.app, crate::tv::PhoneAsked(action));
        Ok(())
    }

    fn phone_mics(&self) -> Option<Arc<dyn PhoneMicrophones>> {
        crate::phones::microphones(&self.app)
    }

    fn phone_warning(&self, client: &str, warning: Option<(&str, &str)>) {
        let told = self.desktop().change_party(&self.app, |party| {
            party.set_phone_warning(client, warning);
            Ok(())
        });
        if let Err(e) = told {
            log::warn!("A phone in the warning: {e}");
        }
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

    fn stage_loading(&self) -> bool {
        sound(&self.app).is_ok_and(|s| s.playback.view().is_loading)
    }

    fn controls(&self) -> PhoneControls {
        let desktop = self.desktop();
        let Ok(sound) = sound(&self.app) else { return PhoneControls::default() };
        let (stage, playback, audio) = (sound.show.stage.view(), sound.playback.view(), sound.show.desk.view());
        let sung_into = sound.show.stage.sung_into();
        let party = lock(&desktop.party);
        let state = stage.state;
        let song = party.on_stage();
        let on_stage =
            party.entry_on_stage().map(|(id, song)| OnStageSong { song_id: song.id.clone(), entry_id: id.to_string() });
        let is_there = song.is_some() && !stage.busy;
        let singers = party.phone_singers(&sung_into);
        let is_duet = party.is_duet_open().is_some();
        let lane = |id: i32| singers.iter().find(|(s, _)| s.player_id == id);
        let configured = sound.show.desk.floor_players();
        let players =
            audio.input.players.iter().filter(|player| player.open || lane(player.id).is_some()).map(|player| PhoneLane {
                id: player.id,
                name: configured.iter().find(|p| p.id == player.id).map_or_else(|| player.name.clone(), |p| p.mic_label()),
                selected: lane(player.id).is_some(),
                singer: lane(player.id).and_then(|(_, name)| name.clone()),
                mix_gain: player.mix_gain,
                voice: is_duet.then(|| lane(player.id).map_or(-2, |(s, _)| s.voice.max(0))),
            });
        PhoneControls {
            voice_names: party.voice_names(),
            playback: state,
            title: song.map(|song| song.title.clone()),
            artist: song.map(|song| song.artist.clone()),
            on_stage,
            is_duet,
            lyrics_hiding: stage.lyrics_hiding,
            is_speed_round: stage.speed_round,
            time: stage.position.filter(|_| state.can_skip()).map(|at| PhoneTime {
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
            speed: stage.speed,
            players: players.collect(),
            // The backend adds the queue
            ..PhoneControls::default()
        }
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

    fn result_open(&self) -> bool {
        sound(&self.app).is_ok_and(|sound| sound.show.stage.view().result_open)
    }

    fn left_over(&self) -> bool {
        lock(&self.desktop().party).left_over()
    }

    fn end_evening(&self) -> Result<Option<i64>, String> {
        crate::history::end_evening(&self.app, self.desktop())
    }

    fn history(&self) -> &History {
        &self.desktop().books.history
    }

    fn youtube(&self) -> Option<YouTubeResolver> {
        Some(sound(&self.app).ok()?.youtube)
    }

    async fn usdb_text(&self, usdb_id: i32, mtime: Option<i64>) -> Option<String> {
        self.away(move |_, desktop| Ok(desktop.usdb.song_text(usdb_id, mtime).ok())).await.ok()?
    }
}

fn load(app: &AppHandle, desktop: &Desktop, from: &LoadFrom, confirmed: bool) -> Result<(), PhoneRefused> {
    match desktop.load(app, from, confirmed).map_err(PhoneRefused::said)? {
        LoadAnswer::Loaded | LoadAnswer::Cancelled => Ok(()),
        LoadAnswer::Failed(why) => Err(PhoneRefused::not_loaded(why)),
        LoadAnswer::Blacklisted(title) => Err(PhoneRefused::said(title)),
    }
}

/// What the host tapped. The moment has been checked.
fn run(app: &AppHandle, desktop: &Desktop, command: GameCommand) -> Answer<()> {
    let sound = sound(app)?;
    let (stage, desk) = (&sound.show.stage, &sound.show.desk);
    match command {
        GameCommand::RemoveFromQueue { song_id } => {
            let id = entry(&song_id)?;
            remove(app, desktop, id).map(drop)
        }
        GameCommand::MoveNext { song_id } => {
            let id = entry(&song_id)?;
            desktop.change_party(app, |party| Ok(party.move_to(id, 0)))
        }
        GameCommand::MoveTo { song_id, before } => {
            let (id, before) = (entry(&song_id)?, before.as_deref().map(entry).transpose()?);
            desktop.change_party(app, |party| party.move_before(id, before).then_some(()).ok_or_else(crate::party::gone))
        }
        GameCommand::MoveUp { song_id } => {
            let id = entry(&song_id)?;
            desktop.change_party(app, |party| Ok(party.move_by(id, -1)))
        }
        GameCommand::MoveDown { song_id } => {
            let id = entry(&song_id)?;
            desktop.change_party(app, |party| Ok(party.move_by(id, 1)))
        }
        GameCommand::SetDuetVoices(choice) => desktop.change_party(app, |party| party.set_voices(&choice)),
        GameCommand::SetSpeed(speed) => Ok(stage.set_speed(speed)),
        GameCommand::SetLyricsHiding(hiding) => Ok(stage.set_lyrics_hiding(hiding)),
        GameCommand::SetSpeedRound(on) => Ok(stage.set_speed_round(on)),
        GameCommand::SetVocalsGain(gain) => Ok(sound.playback.set_track_gains(gain, sound.playback.view().instrumental_gain)),
        GameCommand::SetInstrumentalGain(gain) => Ok(sound.playback.set_track_gains(sound.playback.view().vocals_gain, gain)),
        GameCommand::SetMicGain { player_id, gain } => desk.set_mix_gain(player_id, gain),
        GameCommand::Play => {
            // The phone shows who sings what beside the button
            desktop.change_party(app, |party| Ok(party.agree()))?;
            Ok(stage.play())
        }
        GameCommand::Pause => Ok(stage.pause()),
        GameCommand::Resume => Ok(stage.resume()),
        GameCommand::SkipToLyrics => Ok(_ = stage.skip_to_lyrics()),
        GameCommand::SeekTo(sec) => Ok(_ = stage.skip_to(sec)),
        GameCommand::Load { .. }
        | GameCommand::LoadQueued { .. }
        | GameCommand::LoadNext { .. }
        | GameCommand::SingNow { .. }
        | GameCommand::CancelStart { .. }
        | GameCommand::Restart
        | GameCommand::SkipSong
        | GameCommand::CloseResult
        | GameCommand::HideNotes(_)
        | GameCommand::HidePoints(_)
        | GameCommand::SetVolume(_)
        | GameCommand::Keep(_) => Err(crate::party::gone()),
    }
}

/// Not the song that counts down or is sung, also when the party has not heard of its start yet.
fn remove(app: &AppHandle, desktop: &Desktop, id: u32) -> Answer<bool> {
    let stage = sound(app)?.show.stage.clone();
    desktop.change_party(app, |party| {
        let is_sung = stage.view().state.can_stop() && party.entry_on_stage().is_some_and(|(on, _)| on == id);
        Ok(!is_sung && party.remove(id))
    })
}

/// Loads an entry of the queue and starts it. Of two phones at once one is refused, so exactly one song starts.
fn sing_now(app: &AppHandle, desktop: &Desktop, id: u32, confirmed: bool) -> Result<(), PhoneRefused> {
    let _turn = match desktop.sing_now.try_lock() {
        Ok(turn) => turn,
        Err(TryLockError::Poisoned(turn)) => turn.into_inner(),
        Err(TryLockError::WouldBlock) => return Err(PhoneRefused::coded("loading", "Another song is about to start.")),
    };
    let stage = sound(app).map_err(PhoneRefused::said)?.show.stage.clone();
    let other = || PhoneRefused::coded("other_song", "Another song was chosen meanwhile.");
    let loaded = desktop.load(app, &LoadFrom::Queue(id), confirmed);
    if stage.view().state.can_stop() {
        return Err(in_song());
    }
    match loaded {
        Ok(LoadAnswer::Loaded) => {}
        Ok(LoadAnswer::Cancelled) => return Err(other()),
        Ok(LoadAnswer::Blacklisted(title)) => return Err(PhoneRefused::coded("library.blacklisted_tip", &title)),
        Err(why) if why == crate::party::gone() => return Err(gone()),
        Ok(LoadAnswer::Failed(why)) => return Err(PhoneRefused::not_loaded(why)),
        Err(why) => return Err(PhoneRefused::said(why)),
    }
    // Under the party's lock, which every load takes first: no other song can come between
    let starts = desktop.change_party(app, |party| {
        let is_there = party.entry_on_stage().is_some_and(|(on, _)| on == id);
        if is_there {
            // The phone shows who sings what beside the button
            party.agree();
            stage.play();
        }
        Ok(is_there)
    });
    if starts.map_err(PhoneRefused::said)? { Ok(()) } else { Err(other()) }
}

/// After the stage went back to the loaded song. If another phone started it again at once, it is being sung.
fn start_taken_back(app: &AppHandle, desktop: &Desktop) -> Answer<()> {
    let stage = sound(app)?.show.stage.clone();
    desktop.change_party(app, |party| {
        if stage.view().state == PlaybackState::Loaded {
            party.start_taken_back();
        }
        Ok(())
    })
}

fn gone() -> PhoneRefused {
    PhoneRefused::new("transport.gone", "This song is no longer available")
}

// --- For the host's panel ---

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
    let orders = Orders::new(Tv(app.clone()), Pace::of_options());
    app.manage(orders.clone());
    let (host, of_news) = (Arc::new(GuestHost { app: app.clone(), orders }), app.clone());
    let sidecars = SidecarLocator::new(&desktop.paths);
    let service =
        Service::new(host, desktop.store.clone(), sidecars, languages, &desktop.paths.cache, move |news| tell(&of_news, news));
    app.manage(service);
    crate::history::end_by_itself(app);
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
