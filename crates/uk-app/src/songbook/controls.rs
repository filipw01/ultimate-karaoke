//! Validate phone actions against the current stage and queue.
use uk_core::playback::PlaybackState;
use uk_songbook::{GameCommand, PhoneControls, PhoneRefused, QueueSong};

use super::backend::Backend;
use super::host::{PartyHost, SongLibrary};

pub fn state<H: PartyHost>(backend: &Backend<H>) -> PhoneControls {
    let host = &backend.host;
    let controls = host.controls();
    let marks = host.marks();
    host.look(|party| {
        let queue = party
            .queue
            .iter()
            .enumerate()
            .map(|(i, entry)| QueueSong {
                id: entry.entry_id.clone(),
                title: entry.song.title.clone(),
                artist: entry.song.artist.clone(),
                available: host.library().is_available(&entry.song.source_id),
                song_id: Some(entry.song.id.clone()),
                blacklisted: marks.blacklisted.contains(&entry.song.id),
                is_next: i == party.next_index(),
            })
            .collect();
        PhoneControls { queue, ..controls }
    })
}

/// Checks whether the moment allows it. Returns what is left for the app to do.
pub fn settle<H: PartyHost>(backend: &Backend<H>, command: GameCommand) -> Result<GameCommand, PhoneRefused> {
    let now = backend.host.controls();
    let singing = now.playback.can_stop();
    let offered = |song_id: &str| backend.playable(song_id).map(drop).ok_or_else(song_gone);
    let a_load = || allow(now.can_load, "transport.load_blocked", "A song is playing — stop it (⏹) to load another one");
    let player = |id: &i32| now.players.iter().find(|player| player.id == *id);

    let is_queued = |entry_id: &str| backend.host.look(|party| party.queue.iter().any(|row| row.entry_id == entry_id));
    // On the stage, not yet counted down
    let waits = |entry_id: &str| {
        now.playback == PlaybackState::Loaded && now.on_stage.as_ref().is_some_and(|song| song.entry_id == entry_id)
    };

    match &command {
        GameCommand::Load { song_id } => {
            offered(song_id)?;
            a_load()?;
        }
        GameCommand::LoadNext { confirm_blacklisted } => {
            let next = backend.host.look(|party| party.queue.get(party.next_index()).map(|row| row.entry_id.clone()));
            let english = "Queue is empty. Choose Songs to add a song.";
            let song_id = next.ok_or_else(|| refused("queue.queue_empty_add_songs", english))?;
            return settle(backend, GameCommand::LoadQueued { song_id, confirm_blacklisted: *confirm_blacklisted });
        }
        GameCommand::LoadQueued { song_id: entry_id, confirm_blacklisted } => {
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
        GameCommand::SingNow { song_id: entry_id, confirm_blacklisted } => {
            if singing {
                return Err(in_song());
            }
            if waits(entry_id) && !is_queued(entry_id) {
                return settle(backend, GameCommand::Play);
            }
            let load = GameCommand::LoadQueued { song_id: entry_id.clone(), confirm_blacklisted: *confirm_blacklisted };
            settle(backend, load)?;
        }
        // The stage says whether it is too late
        GameCommand::CancelStart { .. } => {}
        GameCommand::RemoveFromQueue { song_id: entry_id } => {
            (is_queued(entry_id) || waits(entry_id)).then_some(()).ok_or_else(song_gone)?;
        }
        GameCommand::MoveNext { song_id: entry_id } => is_queued(entry_id).then_some(()).ok_or_else(song_gone)?,
        GameCommand::MoveTo { song_id: entry_id, before } => {
            let both = is_queued(entry_id) && before.as_ref().is_none_or(|before| is_queued(before));
            both.then_some(()).ok_or_else(song_gone)?;
        }
        GameCommand::MoveUp { .. } | GameCommand::MoveDown { .. } => {}
        GameCommand::SetDuetVoices(choice) => {
            let mut ids = choice.voice1_player_ids.iter().chain(&choice.voice2_player_ids);
            players_changed(now.is_duet && !singing && ids.all(|id| player(id).is_some_and(|player| player.selected)))?;
        }
        GameCommand::SetSpeed(_) => {
            allow(!now.is_speed_round, "transport.speed_round_controls_speed", "Speed Round controls the speed.")?;
        }
        GameCommand::SetLyricsHiding(_) | GameCommand::SetSpeedRound(_) => {}
        GameCommand::SetVocalsGain(_) => allow(now.has_track_mix, "transport.vocals", "Vocals")?,
        GameCommand::SetInstrumentalGain(_) => allow(now.has_track_mix, "transport.instrumental", "Instrumental")?,
        GameCommand::SetMicGain { player_id, .. } => {
            allow(player(player_id).is_some(), "transport.mix_knob", "Mix knob")?;
        }
        GameCommand::Play => allow(now.can_play, "transport.play", "Play (with a countdown)")?,
        GameCommand::Pause => allow(now.can_pause, "transport.pause", "Pause")?,
        GameCommand::Resume => allow(now.can_resume, "transport.resume", "Resume")?,
        GameCommand::SeekTo(_) => skip(now.time.is_some())?,
        GameCommand::SkipToLyrics => skip(now.time.is_some_and(|time| time.can_skip_to_lyrics))?,
        GameCommand::CloseResult => {
            allow(backend.host.result_open(), "sofa.result_closed", "The scores are closed already.")?;
        }
        GameCommand::Restart
        | GameCommand::SkipSong
        | GameCommand::Keep(_)
        | GameCommand::HideNotes(_)
        | GameCommand::HidePoints(_)
        | GameCommand::SetVolume(_) => {}
    }
    Ok(command)
}

fn allow(is_allowed: bool, key: &str, english: &str) -> Result<(), PhoneRefused> {
    if is_allowed { Ok(()) } else { Err(refused(key, english)) }
}

fn skip(is_allowed: bool) -> Result<(), PhoneRefused> {
    allow(is_allowed, "transport.skip_not_now", "Nothing to skip right now")
}

fn refused(key: &str, english: &str) -> PhoneRefused {
    PhoneRefused::new(key, english)
}

/// "Sing now" while somebody sings, or is about to.
pub fn in_song() -> PhoneRefused {
    PhoneRefused::coded("in_song", "A song is running.")
}

fn song_gone() -> PhoneRefused {
    refused("transport.gone", "This song is no longer available")
}

fn players_changed(is_allowed: bool) -> Result<(), PhoneRefused> {
    let english = "The players changed — assign the voices again";
    allow(is_allowed, "transport.players_changed_assign_voices", english)
}
