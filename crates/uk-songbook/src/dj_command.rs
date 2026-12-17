use serde::Deserialize;
use uk_core::game::{Difficulty, DuetChoice, LyricsHiding};
use uk_core::localization::text;
use uk_core::players::mix_scale;

use crate::DjRefused;

/// As the DJ page sends it. Only the fields of the named action are read.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DjAction {
    pub action: Option<String>,
    pub song_id: Option<String>,
    pub request_id: Option<String>,
    pub player_ids: Option<Vec<i32>>,
    pub player_id: Option<i32>,
    pub open: Option<bool>,
    pub muted: Option<bool>,
    pub confirm_blacklisted: Option<bool>,
    pub enabled: Option<bool>,
    pub value: Option<f64>,
    pub voice1_player_ids: Option<Vec<i32>>,
    pub voice2_player_ids: Option<Vec<i32>>,
    pub difficulty: Option<String>,
    pub name: Option<String>,
}

impl DjAction {
    /// The switch for guests' requests is the songbook's own, not the app's.
    pub(crate) fn requests_open(&self) -> Option<Option<bool>> {
        let is_switch = self.action.as_deref().is_some_and(|action| action.trim().eq_ignore_ascii_case("requests"));
        is_switch.then_some(self.open)
    }
}

/// What the DJ wants, complete and in range.
#[derive(Debug, Clone, PartialEq)]
pub enum DjCommand {
    /// From the library into the Game Player.
    Load {
        song_id: String,
    },
    Queue {
        song_id: String,
    },
    /// A song loaded from the queue leaves it. Blacklisted ones need the DJ's confirmation.
    LoadNext {
        confirm_blacklisted: bool,
    },
    LoadQueued {
        song_id: String,
        confirm_blacklisted: bool,
    },
    AcceptRequest {
        request_id: String,
    },
    /// Accepts it too, once it is loaded.
    LoadRequest {
        request_id: String,
    },
    DismissRequest {
        request_id: String,
    },
    RemoveFromQueue {
        song_id: String,
    },
    MoveUp {
        song_id: String,
    },
    MoveDown {
        song_id: String,
    },
    ClearQueue,
    /// Who sings the next song, at most four.
    SetPlayers(Vec<i32>),
    /// Nobody twice, at least one.
    SetDuetVoices(DuetChoice),
    /// 0.5–2.
    SetSpeed(f64),
    SetLyricsHiding(LyricsHiding),
    SetSpeedRound(bool),
    /// This and the other gains: 0–1.
    SetGameGain(f64),
    SetVocalsGain(f64),
    SetInstrumentalGain(f64),
    /// The gain, made from the place of the phone's MIX knob.
    SetMicGain {
        player_id: i32,
        gain: f64,
    },
    SetMicMuted {
        player_id: i32,
        muted: bool,
    },
    SetDifficulty {
        player_id: i32,
        difficulty: Difficulty,
    },
    Play,
    Pause,
    Resume,
    Stop,
    /// Ten seconds.
    SkipForward,
    SkipToLyrics,
    /// To this game time, forward only.
    SkipTo(f64),
    CancelLoad,
    Home,
    Preview,
    /// The name as typed; blank: the day is shown.
    StartSession {
        name: String,
    },
    EndSession,
    /// Who sings as this player. As typed; blank: "Player 1" again.
    SetSingerName {
        player_id: i32,
        name: String,
    },
}

impl TryFrom<DjAction> for DjCommand {
    type Error = DjRefused;

    fn try_from(sent: DjAction) -> Result<Self, DjRefused> {
        let confirm_blacklisted = sent.confirm_blacklisted == Some(true);
        let song_id = || sent.song_id.clone().filter(|id| !id.trim().is_empty()).ok_or_else(song_gone);
        let gain = |key, english| sent.value.filter(|gain| (0.0..=1.0).contains(gain)).ok_or_else(|| refused(key, english));

        Ok(match sent.action.as_deref().unwrap_or_default().trim().to_ascii_lowercase().as_str() {
            "load" => Self::Load { song_id: song_id()? },
            "queue" => Self::Queue { song_id: song_id()? },
            "load-next" => Self::LoadNext { confirm_blacklisted },
            "load-queue" => Self::LoadQueued { song_id: song_id()?, confirm_blacklisted },
            "accept-request" => Self::AcceptRequest { request_id: sent.request_id.ok_or_else(song_gone)? },
            "load-request" => Self::LoadRequest { request_id: sent.request_id.ok_or_else(song_gone)? },
            "dismiss-request" => Self::DismissRequest {
                request_id: sent.request_id.ok_or_else(|| refused("guest.too_late", "Too late — the DJ already decided"))?,
            },
            "remove-queue" => Self::RemoveFromQueue { song_id: song_id()? },
            "move-up" => Self::MoveUp { song_id: song_id()? },
            "move-down" => Self::MoveDown { song_id: song_id()? },
            "clear-queue" => Self::ClearQueue,
            "players" => Self::SetPlayers(sent.player_ids.filter(|ids| ids.len() <= MAX_PLAYERS).ok_or_else(players_changed)?),
            "duet-voices" => Self::SetDuetVoices(duet_choice(sent.voice1_player_ids, sent.voice2_player_ids)?),
            "speed" => Self::SetSpeed(sent.value.filter(|speed| (0.5..=2.0).contains(speed)).ok_or_else(|| {
                refused(
                    "game_player.speed_tip",
                    "Speed — slower to practise a song (the pitch stays the same). Back to 1× with every new song.",
                )
            })?),
            "lyrics-hiding" => {
                let step = sent.value.filter(|step| step.fract() == 0.0 && (0.0..=5.0).contains(step));
                let hiding = step.and_then(|step| LyricsHiding::from_step(step as u8));
                Self::SetLyricsHiding(hiding.ok_or_else(|| refused("dj.hide_lyrics", "Hide lyrics"))?)
            }
            "speed-round" => Self::SetSpeedRound(
                sent.enabled.ok_or_else(|| refused("dj.speed_round", "Speed round (three 0.75×–1.5× ramps)"))?,
            ),
            "gain" => Self::SetGameGain(gain("game_player.song_knob", "Song knob")?),
            "vocals-gain" => Self::SetVocalsGain(gain("dj.vocals", "Vocals")?),
            "instrumental-gain" => Self::SetInstrumentalGain(gain("dj.instrumental", "Instrumental")?),
            "mic-mix" => {
                let refused = || refused("game_player.mix_knob", "Mix knob");
                Self::SetMicGain {
                    player_id: sent.player_id.ok_or_else(refused)?,
                    gain: mix_scale::to_gain(gain("game_player.mix_knob", "Mix knob")?),
                }
            }
            "mic-mute" => {
                let refused = || refused("game_player.mute_speakers", "Mute in the speakers");
                Self::SetMicMuted { player_id: sent.player_id.ok_or_else(refused)?, muted: sent.muted.ok_or_else(refused)? }
            }
            "difficulty" => {
                let difficulty = match sent.difficulty.as_deref() {
                    Some("Easy") => Some(Difficulty::Easy),
                    Some("Medium") => Some(Difficulty::Medium),
                    Some("Hard") => Some(Difficulty::Hard),
                    _ => None,
                };
                let refused = || refused("difficulty.tip", "How exactly the pitch must match");
                Self::SetDifficulty {
                    player_id: sent.player_id.ok_or_else(refused)?,
                    difficulty: difficulty.ok_or_else(refused)?,
                }
            }
            "play" => Self::Play,
            "pause" => Self::Pause,
            "resume" => Self::Resume,
            "stop" => Self::Stop,
            "skip-forward" => Self::SkipForward,
            "skip-lyrics" => Self::SkipToLyrics,
            "seek" => Self::SkipTo(
                sent.value
                    .filter(|sec| sec.is_finite())
                    .ok_or_else(|| refused("game_player.skip_not_now", "Nothing to skip right now"))?,
            ),
            "cancel-load" => Self::CancelLoad,
            "home" => Self::Home,
            "preview" => Self::Preview,
            "session-start" => Self::StartSession { name: sent.name.unwrap_or_default() },
            "session-end" => Self::EndSession,
            "singer-name" => Self::SetSingerName {
                player_id: sent.player_id.filter(|id| (1..=MAX_PLAYERS as i32).contains(id)).ok_or_else(not_understood)?,
                name: sent.name.unwrap_or_default(),
            },
            _ => return Err(not_understood()),
        })
    }
}

const MAX_PLAYERS: usize = 4;

fn duet_choice(voice1: Option<Vec<i32>>, voice2: Option<Vec<i32>>) -> Result<DuetChoice, DjRefused> {
    let (Some(voice1), Some(voice2)) = (voice1, voice2) else { return Err(players_changed()) };
    let mut assigned: Vec<i32> = voice1.iter().chain(&voice2).copied().collect();
    if let [only] = assigned[..] {
        return Ok(DuetChoice::solo(only));
    }

    let count = assigned.len();
    assigned.sort_unstable();
    assigned.dedup();
    if count == 0 || assigned.len() != count || voice1.len() > MAX_PLAYERS || voice2.len() > MAX_PLAYERS {
        return Err(players_changed());
    }

    Ok(DuetChoice { voice1_player_ids: voice1, voice2_player_ids: voice2 })
}

fn refused(key: &str, english: &str) -> DjRefused {
    DjRefused(text::get(key, english))
}

fn song_gone() -> DjRefused {
    refused("guest.gone", "This song is no longer available")
}

fn players_changed() -> DjRefused {
    refused("game_player.players_changed_assign_voices", "The players changed — assign the voices again")
}

pub(crate) fn not_understood() -> DjRefused {
    refused("guest.send_failed", "Could not send the request")
}
