//! The DJ's phone: what it shows of the queue and the requests, and which taps count.

use uk_core::localization::text;
use uk_core::songs::Song;
use uk_songbook::{DjCommand, DjRefused, DjSong, DjState};

use super::backend::Backend;
use super::host::{PartyHost, SongLibrary};

pub fn state<H: PartyHost>(backend: &Backend<H>, client_id: Option<&str>) -> DjState {
    let (host, library) = (&backend.host, backend.host.library());
    let (songs, marks, background) = (backend.offer.songs(library), host.marks(), host.background());
    let (controls, blacklisted) = (host.controls(), &marks.blacklisted);
    let (rating, session) = (backend.rating_card(client_id), host.history().open_on_phone());
    let row = |id: String, song: &Song, guest: Option<String>| DjSong {
        id,
        title: song.title.clone(),
        artist: song.artist.clone(),
        guest,
        available: library.is_available(&song.source_id),
        song_id: Some(song.id.clone()),
        ..DjSong::default()
    };
    host.look(|party| {
        let queue = party.queue.iter().enumerate().map(|(i, entry)| {
            let guest = party.viewed(|view| party.desk.requester_of(&entry.song.id, view).map(|r| r.guest.to_owned()));
            DjSong {
                blacklisted: blacklisted.contains(&entry.song.id),
                is_next: i == party.next_index(),
                ..row(entry.entry_id.clone(), entry.song, guest)
            }
        });
        let requests = party.desk.waiting().into_iter().filter_map(|request| {
            let song = songs.find(&request.song_id)?;
            Some(row(request.id, song, Some(request.guest)))
        });
        DjState {
            queue: queue.collect(),
            requests: requests.collect(),
            rating,
            session,
            background_track: background.track,
            background_enabled: background.enabled,
            ..controls
        }
    })
}

/// Checks whether the moment allows it. Returns what is left for the app to do.
pub fn settle<H: PartyHost>(backend: &Backend<H>, command: DjCommand) -> Result<Option<DjCommand>, DjRefused> {
    let now = backend.host.controls();
    let singing = now.playback.can_stop();
    let offered = |song_id: &str| backend.playable(song_id).map(drop).ok_or_else(song_gone);
    let a_load = || allow(now.can_load, "game_player.load_blocked", "A song is playing — stop it (⏹) to load another one");
    let player = |id: &i32| now.players.iter().find(|player| player.id == *id);

    match &command {
        DjCommand::Load { song_id } => {
            offered(song_id)?;
            a_load()?;
        }
        DjCommand::Queue { song_id } => offered(song_id)?,
        DjCommand::LoadNext { confirm_blacklisted } => {
            let next = backend.host.look(|party| party.queue.get(party.next_index()).map(|row| row.entry_id.clone()));
            let english = "Queue is empty — add songs from the library or the preview player";
            let song_id = next.ok_or_else(|| refused("queue.queue_empty_add_songs", english))?;
            return settle(backend, DjCommand::LoadQueued { song_id, confirm_blacklisted: *confirm_blacklisted });
        }
        DjCommand::LoadQueued { song_id: entry_id, confirm_blacklisted } => {
            let song = backend.host.look(|party| {
                let row = party.queue.iter().find(|row| row.entry_id == *entry_id);
                row.map(|row| (row.song.id.clone(), row.song.source_id.clone()))
            });
            let (song_id, source_id) = song.ok_or_else(song_gone)?;
            if !backend.host.library().is_available(&source_id) {
                return Err(song_gone());
            }

            let confirmed = *confirm_blacklisted || !backend.host.marks().blacklisted.contains(&song_id);
            let english = "Blacklisted: guests can't see or request it; loading it asks first";
            allow(confirmed, "library.blacklisted_tip", english)?;
            a_load()?;
        }
        DjCommand::AcceptRequest { request_id } | DjCommand::LoadRequest { request_id } => {
            let request = backend.host.look(|party| party.desk.find(request_id)).ok_or_else(song_gone)?;
            offered(&request.song_id)?;
            if matches!(command, DjCommand::LoadRequest { .. }) {
                a_load()?;
            }
        }
        DjCommand::DismissRequest { request_id } => {
            let was_waiting = backend.host.change_requests(|desk, _| desk.dismiss(request_id));
            allow(was_waiting, "guest.too_late", "Too late — the DJ already decided")?;
            return Ok(None);
        }
        DjCommand::RemoveFromQueue { song_id: entry_id } => {
            let is_there = backend.host.look(|party| party.queue.iter().any(|row| row.entry_id == *entry_id));
            is_there.then_some(()).ok_or_else(song_gone)?;
        }
        DjCommand::MoveUp { .. } | DjCommand::MoveDown { .. } | DjCommand::ClearQueue => {}
        DjCommand::SetPlayers(ids) => {
            players_changed(!singing && ids.iter().all(|id| player(id).is_some()))?;
        }
        DjCommand::SetDuetVoices(choice) => {
            let mut ids = choice.voice1_player_ids.iter().chain(&choice.voice2_player_ids);
            players_changed(now.is_duet && !singing && ids.all(|id| player(id).is_some_and(|player| player.selected)))?;
        }
        DjCommand::SetSpeed(_) => {
            allow(!now.is_speed_round, "dj.speed_round_controls_speed", "Speed Round controls the speed.")?;
        }
        DjCommand::SetLyricsHiding(_) | DjCommand::SetSpeedRound(_) | DjCommand::SetGameGain(_) => {}
        DjCommand::SetVocalsGain(_) => allow(now.has_track_mix, "dj.vocals", "Vocals")?,
        DjCommand::SetInstrumentalGain(_) => allow(now.has_track_mix, "dj.instrumental", "Instrumental")?,
        DjCommand::SetDifficulty { player_id, .. } => {
            allow(!singing, "difficulty.locked", "Locked while a song runs — applies from the next song")?;
            allow(player(player_id).is_some(), "difficulty.tip", "How exactly the pitch must match")?;
        }
        DjCommand::SetMicGain { player_id, .. } => {
            allow(player(player_id).is_some(), "game_player.mix_knob", "Mix knob")?;
        }
        DjCommand::SetMicMuted { player_id, .. } => {
            allow(player(player_id).is_some(), "game_player.mute_speakers", "Mute in the speakers")?;
        }
        DjCommand::Play => allow(now.can_play, "game_player.play", "Play (countdown on the displays)")?,
        DjCommand::Pause => allow(now.can_pause, "game_player.pause", "Pause")?,
        DjCommand::Resume => allow(now.can_resume, "game_player.resume", "Resume")?,
        DjCommand::Stop => allow(now.can_stop, "game_player.stop_show_scores", "Stop — show the scores")?,
        DjCommand::SkipForward | DjCommand::SkipTo(_) => skip(now.time.is_some())?,
        DjCommand::SkipToLyrics => skip(now.time.is_some_and(|time| time.can_skip_to_lyrics))?,
        DjCommand::CancelLoad => allow(now.can_cancel_load, "player.cancel_loading", "Stop loading")?,
        DjCommand::Home => allow(now.can_home, "game_player.status_ready", "Ready")?,
        DjCommand::Preview => allow(now.can_preview, "game_player.show_get_ready_screen", "Show the get-ready screen")?,
        // While one is open the app starts no other.
        DjCommand::StartSession { .. } | DjCommand::SetSingerName { .. } => {}
        DjCommand::EndSession => {
            allow(backend.host.history().open_session().is_some(), "session.no_session", "No singing session is running.")?;
        }
    }
    Ok(Some(command))
}

fn allow(is_allowed: bool, key: &str, english: &str) -> Result<(), DjRefused> {
    if is_allowed { Ok(()) } else { Err(refused(key, english)) }
}

fn skip(is_allowed: bool) -> Result<(), DjRefused> {
    allow(is_allowed, "game_player.skip_not_now", "Nothing to skip right now")
}

fn refused(key: &str, english: &str) -> DjRefused {
    DjRefused(text::get(key, english))
}

fn song_gone() -> DjRefused {
    refused("guest.gone", "This song is no longer available")
}

fn players_changed(is_allowed: bool) -> Result<(), DjRefused> {
    let english = "The players changed — assign the voices again";
    allow(is_allowed, "game_player.players_changed_assign_voices", english)
}
