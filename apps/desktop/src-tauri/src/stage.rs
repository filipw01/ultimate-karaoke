//! The commands of the host's side: players, queue, requests and the song on stage. The rules are in [`crate::party`]; here
//! they meet the library, USDB, the settings file and the page.

// One line for each command, most of which answer nothing
#![allow(clippy::unit_arg)]

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, State};
use uk_app::playback::{LoadError, Problem};
use uk_core::localization::{Said, text};
use uk_core::players::{NameRefused, NextSinger};
use uk_core::songbook::NewRequest;
use uk_core::songs::Song;
use uk_songbook::{QueueAdd, QueueRefused, SingerChange, SingerRefused};
use uk_store::documents::{Document, PlayersDocument};

use crate::check::Check;
use crate::commands::{Answer, away};
use crate::desktop::{Desktop, lock, send};
use crate::game;
use crate::loading::{Failure, FailuresChanged, resolve};
use crate::party::{LoadFrom, NamedSinger, Party, PartyChanged, Who};
use crate::player::tell_card;
use crate::sound::sound;
use crate::youtube::tell_failure;

impl Desktop {
    /// Changes the party, saves what is kept over a restart, and tells the page and the engine.
    pub fn change_party<T>(&self, app: &AppHandle, change: impl FnOnce(&mut Party) -> Answer<T>) -> Answer<T> {
        let (answer, news, is_other, unload) = {
            let mut party = lock(&self.party);
            let kept = party.to_save();
            let answer = change(&mut party)?;
            let unload = party.discard_stale_preload();
            let news = self.look_at(&mut party);
            // After the look: it drops the names of guests whose song is gone
            let now = party.to_save();
            let is_other = now != kept;
            if is_other {
                party.touch(Utc::now());
                party.to_save().save(&self.store).map_err(|e| e.to_string())?;
            }
            (answer, news, is_other, unload)
        };
        if unload {
            sound(app)?.playback.unload().map_err(|e| e.text())?;
        }
        send(app, news);
        if is_other {
            game::party_acted(app);
        }
        self.tell_the_stage(app);
        self.leave_the_machine_to_the_singers(app);
        Ok(answer)
    }

    /// Who sings, for the stage and the player card, and under which names.
    fn tell_the_stage(&self, app: &AppHandle) {
        let Ok(sound) = sound(app) else { return };
        let (singers, names) = {
            let party = lock(&self.party);
            // The countdown fixes names, voices and difficulty for the whole round.
            if party.is_singing() {
                drop(party);
                return tell_card(app, self);
            }
            (party.lineup(), party.lane_names())
        };
        // Before the song starts: whose points they are. A name typed in the settings stays for an unnamed voice.
        let mut named = lock(&self.named_lanes);
        for (mic, name) in names {
            let name = match name {
                Some(name) => {
                    named.insert(mic);
                    name
                }
                None if named.remove(&mic) => String::new(),
                None => continue,
            };
            if let Err(e) = sound.show.desk.set_singer_name(mic, &name) {
                log::warn!("The name of microphone {mic}: {e}");
            }
        }
        drop(named);
        let mut told = lock(&self.told_singers);
        if *told != singers {
            told.clone_from(&singers);
            sound.show.stage.set_lineup(singers);
        }
        drop(told);
        tell_card(app, self);
    }

    fn look_at(&self, party: &mut Party) -> PartyChanged {
        let ids: HashSet<String> = party.song_ids().into_iter().collect();
        let all = if ids.is_empty() { Default::default() } else { self.library.songs() };
        let songs: HashMap<_, _> = all
            .iter()
            .filter(|song| ids.contains(&song.id))
            .map(|song| {
                let there = self.library.is_available(&song.source_id);
                (song.id.clone(), (song.clone(), (!there).then(|| self.library.unavailable_tip(song))))
            })
            .collect();
        party.changed(&songs)
    }

    /// The engine works in the background while somebody sings.
    fn leave_the_machine_to_the_singers(&self, app: &AppHandle) {
        let mut told = lock(&self.told_singing);
        let singing = lock(&self.party).is_singing();
        if *told != singing {
            *told = singing;
            self.engine.set_singing(app, singing);
        }
    }

    /// Songs came, went, or can be used again.
    pub fn refresh_party(&self, app: &AppHandle) {
        let news = {
            let mut party = lock(&self.party);
            self.look_at(&mut party)
        };
        send(app, news);
    }
}

#[tauri::command]
pub async fn party(app: AppHandle) -> Answer<PartyChanged> {
    away(app, |_, desktop| desktop.look_at(&mut lock(&desktop.party))).await
}

/// Who sings the songs queued from now on. Empty: everyone who is set up.
#[tauri::command]
pub async fn set_new_songs_for(app: AppHandle, players: Vec<i32>) -> Answer<()> {
    away(app, move |app, desktop| desktop.change_party(app, |party| Ok(party.set_new_songs_for(players)))).await?
}

/// `players`: null: whoever new songs are for.
#[tauri::command]
pub async fn enqueue(app: AppHandle, song_id: String, players: Option<Vec<i32>>) -> Answer<()> {
    away(app, move |app, desktop| {
        let song = desktop.song(&song_id).ok_or("this song is no longer in the library")?;
        desktop.change_party(app, |party| Ok(party.enqueue(song, players)))
    })
    .await?
}

#[tauri::command]
pub async fn remove_from_queue(app: AppHandle, entry_id: u32) -> Answer<()> {
    away(app, move |app, desktop| desktop.change_party(app, |party| Ok(_ = party.remove(entry_id)))).await?
}

/// `place` 0 is the next song.
#[tauri::command]
pub async fn move_in_queue(app: AppHandle, entry_id: u32, place: u32) -> Answer<()> {
    away(app, move |app, desktop| desktop.change_party(app, |party| Ok(party.move_to(entry_id, place as usize)))).await?
}

#[tauri::command]
pub async fn clear_queue(app: AppHandle) -> Answer<()> {
    away(app, |app, desktop| desktop.change_party(app, |party| Ok(party.clear()))).await?
}

/// `entry_id` null: the song on stage.
#[tauri::command]
pub async fn set_who_sings(app: AppHandle, entry_id: Option<u32>, who: Who) -> Answer<()> {
    away(app, move |app, desktop| desktop.change_party(app, |party| party.set_who(entry_id, who))).await?
}

/// Tonight's names and unnamed voices for a song, chosen by the host: of the entry in the queue, or for a new one, `next` or at
/// the end. The answer is the entry's id.
#[tauri::command]
pub async fn name_singers(
    app: AppHandle,
    song_id: String,
    entry_id: Option<u32>,
    singers: Vec<NamedSinger>,
    next: bool,
) -> Answer<u32> {
    away(app, move |app, desktop| {
        let song = desktop.song(&song_id).ok_or("this song is no longer in the library")?;
        let singers = singers.into_iter().map(NextSinger::from).collect();
        let add = QueueAdd { song_id, singers, next, client_id: String::new() };
        desktop.change_party(app, |party| {
            party.name_singers(song, entry_id, &add).map_err(|why| match why {
                QueueRefused::UnknownSinger(name) => {
                    text::format("party.unknown_singer", "{0} is no longer there tonight.", &[name.as_str().into()])
                }
                QueueRefused::Singers => {
                    text::format("party.singers_do_not_fit", "1 to {0} singers can sing a song.", &[party.most_singers().into()])
                }
                other => other.to_string(),
            })
        })
    })
    .await?
}

/// One of tonight's singers without a phone. A name that is there already is that singer. The answer is the name as kept.
#[tauri::command]
pub async fn add_singer(app: AppHandle, name: String) -> Answer<String> {
    away(app, move |app, desktop| {
        desktop.change_party(app, |party| {
            if let Some(there) = party.evening().find(&name) {
                return Ok(there.name.clone());
            }
            party.change_singers(SingerChange::Add { name: name.clone() }).map_err(|why| match why {
                SingerRefused::Name(NameRefused::MicName) => {
                    text::format("sofa.refused_mic_name", "“{0}” is the name of a microphone.", &[name.as_str().into()])
                }
                other => other.to_string(),
            })
        })
    })
    .await?
}

#[tauri::command]
pub async fn accept_request(app: AppHandle, request_id: String) -> Answer<()> {
    away(app, move |app, desktop| desktop.change_party(app, |party| party.accept(&request_id, |id| desktop.song(id)))).await?
}

#[tauri::command]
pub async fn dismiss_request(app: AppHandle, request_id: String) -> Answer<()> {
    away(app, move |app, desktop| desktop.change_party(app, |party| Ok(party.dismiss(&request_id)))).await?
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
pub enum LoadAnswer {
    Loaded,
    /// Nothing happened: the host has to confirm this song's title first.
    Blacklisted(String),
    /// Why, for a phone. The page hears it from [`crate::youtube::SongFailed`].
    Failed(Vec<Said>),
    /// Another song was chosen meanwhile, or the host stopped it.
    Cancelled,
}

/// Puts a song on stage. Takes as long as USDB and the player need.
#[tauri::command]
pub async fn load_song(app: AppHandle, from: LoadFrom, confirmed: bool) -> Answer<LoadAnswer> {
    away(app, move |app, desktop| desktop.load(app, &from, confirmed)).await?
}

impl Desktop {
    /// Blocks.
    pub fn load(&self, app: &AppHandle, from: &LoadFrom, confirmed: bool) -> Answer<LoadAnswer> {
        let sound = sound(app)?;
        let (song, who) = lock(&self.party).wanted(from, |id| self.song(id))?;
        if !confirmed && self.is_blacklisted(&song.id) {
            return Ok(LoadAnswer::Blacklisted(song.title));
        }
        let mut is_too_late = false;
        let ticket = self.change_party(app, |party| {
            // The party hears of a start a moment later than the stage
            let state = sound.show.stage.view().state;
            is_too_late = matches!(from, LoadFrom::Ahead(_)) && !party.may_load_ahead(state);
            if is_too_late {
                return Ok(None);
            }
            if state.can_stop() {
                return Err(text::get("transport.load_blocked", "A song is playing — stop it (⏹) to load another one"));
            }
            if let LoadFrom::Queue(id) = from
                && party.use_preload(*id)
            {
                return Ok(None);
            }
            party.begin_loading(&song).map(Some)
        })?;
        if is_too_late {
            return Ok(LoadAnswer::Cancelled);
        }
        let Some(ticket) = ticket else { return Ok(LoadAnswer::Loaded) };
        let mut full = None;
        let loaded = sound.playback.load(&song, || {
            let song = resolve(&song, &self.library, &self.usdb)?;
            full = Some(song.clone());
            Ok(song)
        });
        if loaded.is_ok()
            && let Some(full) = full
        {
            if self.failures.loaded(&song) {
                send(app, FailuresChanged);
            }
            let on_stage = self.change_party(app, |party| Ok(party.loaded(ticket, full, who, from)))?;
            return Ok(if on_stage { LoadAnswer::Loaded } else { LoadAnswer::Cancelled });
        }
        let was_wanted = self.change_party(app, |party| Ok(party.end_loading(ticket)))?;
        Ok(match loaded {
            Err(LoadError::Failed(problem)) => {
                mark(app, self, &song, &problem);
                if was_wanted {
                    tell_failure(app, &text::get("transport.cannot_load", "Song cannot be loaded"), &problem);
                    LoadAnswer::Failed(problem.reasons)
                } else {
                    LoadAnswer::Cancelled
                }
            }
            _ => LoadAnswer::Cancelled,
        })
    }
}

/// Logs why a song did not load or broke off. A song at fault is marked in the library.
pub fn mark(app: &AppHandle, desktop: &Desktop, song: &Song, problem: &Problem) {
    let reasons = problem.text();
    log::warn!("{}: {reasons}\n{}", song.id, problem.details.as_deref().unwrap_or_default());
    if problem.is_of_the_song {
        desktop.failures.failed(song, &reasons);
        send(app, FailuresChanged);
    }
}

#[tauri::command]
pub async fn cancel_loading(app: AppHandle) -> Answer<()> {
    away(app, |app, desktop| {
        if let Ok(sound) = sound(app) {
            sound.playback.cancel_load();
        }
        desktop.change_party(app, |party| Ok(party.cancel_loading()))
    })
    .await?
}

#[tauri::command]
pub async fn load_failures(app: AppHandle) -> Answer<Vec<Failure>> {
    away(app, |_, desktop| {
        let songs: &[Song] = &desktop.library.songs();
        desktop.failures.of(songs)
    })
    .await
}

/// As if a guest had asked on the songbook, which is not wired in yet. Only in a check.
#[tauri::command]
pub async fn check_request(app: AppHandle, check: State<'_, Check>, song_id: String, guest: String) -> Answer<()> {
    if !check.is_on() {
        return Ok(());
    }
    away(app, move |app, desktop| {
        desktop.change_party(app, |party| party.request(NewRequest { song_id: &song_id, guest: &guest, client_id: &guest }))
    })
    .await?
}

/// As the last run left it; empty if that evening is over ([`Party::is_over`]). `last_evening`: when the last one ended.
pub fn open_party(store: &uk_store::JsonSettingsStore, songs: &[Song], last_evening: Option<DateTime<Utc>>) -> Party {
    let now = Utc::now();
    let by_id: HashMap<&str, &Song> = songs.iter().map(|song| (song.id.as_str(), song)).collect();
    let mut players = PlayersDocument::load(store).players;
    // Wait for the desk to report open streams before offering a microphone.
    players.iter_mut().for_each(|p| p.active = false);
    let mut party = Party::restore(Document::load(store), players, |id| by_id.get(id).copied().cloned());
    party.defaults = Document::load(store);
    party.changed_before(last_evening, now);
    if party.is_over(now) {
        log::info!("The last evening is over: its names and its queue are emptied");
        let mut kept = PlayersDocument::load(store);
        for player in &mut kept.players {
            player.singer_name.take_if(|name| party.evening().find(name).is_some());
        }
        party.end_evening();
        let saved = kept.save(store).and_then(|()| party.to_save().save(store));
        if let Err(e) = saved {
            log::warn!("The last evening could not be emptied: {e}");
        }
    }
    party
}
