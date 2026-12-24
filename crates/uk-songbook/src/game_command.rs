use serde::Deserialize;
use uk_core::game::{DuetChoice, LyricsHiding};
use uk_core::players::mix_scale;

use crate::PhoneRefused;

/// As the phone sends it. Only the fields of the named action are read.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ControlAction {
    pub action: Option<String>,
    pub song_id: Option<String>,
    /// "move-to": the entry it goes in front of; none: to the end.
    pub before: Option<String>,
    /// "cancel-start": the start it means.
    pub start_id: Option<String>,
    pub player_id: Option<i32>,
    pub confirm_blacklisted: Option<bool>,
    pub enabled: Option<bool>,
    pub value: Option<f64>,
    pub voice1_player_ids: Option<Vec<i32>>,
    pub voice2_player_ids: Option<Vec<i32>>,
}

/// What the phone asks for, complete and in range.
#[derive(Debug, Clone, PartialEq)]
pub enum GameCommand {
    /// From the library into the Game Player.
    Load {
        song_id: String,
    },
    /// A song loaded from the queue leaves it. Blacklisted ones need confirmation.
    LoadNext {
        confirm_blacklisted: bool,
    },
    LoadQueued {
        song_id: String,
        confirm_blacklisted: bool,
    },
    RemoveFromQueue {
        song_id: String,
    },
    /// To the top of the queue.
    MoveNext {
        song_id: String,
    },
    /// In front of the entry `before`; `None`: to the end.
    MoveTo {
        song_id: String,
        before: Option<String>,
    },
    /// Loads an entry of the queue and starts it, between songs only.
    SingNow {
        song_id: String,
        confirm_blacklisted: bool,
    },
    /// Takes the start back that has this [`PhoneStart::id`](crate::PhoneStart::id), while it counts down.
    CancelStart {
        start_id: String,
    },
    MoveUp {
        song_id: String,
    },
    MoveDown {
        song_id: String,
    },
    /// Nobody twice, at least one.
    SetDuetVoices(DuetChoice),
    /// 0.5–2.
    SetSpeed(f64),
    SetLyricsHiding(LyricsHiding),
    SetSpeedRound(bool),
    /// This and the other gains: 0–1.
    SetVocalsGain(f64),
    SetInstrumentalGain(f64),
    /// The gain, made from the place of the phone's MIX knob.
    SetMicGain {
        player_id: i32,
        gain: f64,
    },
    Play,
    Pause,
    Resume,
    SkipToLyrics,
    /// The song that runs, from its start.
    Restart,
    /// The song that runs ends; the next one comes.
    SkipSong,
    /// The result on the TV.
    CloseResult,
    /// To this game time, back as well as forward.
    SeekTo(f64),
    /// Only the words, still scored.
    HideNotes(bool),
    /// Shown at the end only.
    HidePoints(bool),
    /// Speed, speed round and hiding stay for the next songs instead of going back with each.
    Keep(bool),
    /// "Everything": the app's output volume, songs, the music between them and the voices, 0–1.
    SetVolume(f64),
}

impl TryFrom<ControlAction> for GameCommand {
    type Error = PhoneRefused;

    fn try_from(sent: ControlAction) -> Result<Self, PhoneRefused> {
        let confirm_blacklisted = sent.confirm_blacklisted == Some(true);
        let song_id = || sent.song_id.clone().filter(|id| !id.trim().is_empty()).ok_or_else(song_gone);
        let gain = |key, english| sent.value.filter(|gain| (0.0..=1.0).contains(gain)).ok_or_else(|| refused(key, english));

        let switch = |to: fn(bool) -> Self| sent.enabled.map(to).ok_or_else(not_understood);
        Ok(match sent.action.as_deref().unwrap_or_default().trim().to_ascii_lowercase().as_str() {
            "load" => Self::Load { song_id: song_id()? },
            "load-next" => Self::LoadNext { confirm_blacklisted },
            "load-queue" => Self::LoadQueued { song_id: song_id()?, confirm_blacklisted },
            "remove-queue" => Self::RemoveFromQueue { song_id: song_id()? },
            "move-next" => Self::MoveNext { song_id: song_id()? },
            "move-to" => Self::MoveTo { song_id: song_id()?, before: sent.before.clone().filter(|id| !id.trim().is_empty()) },
            "sing-now" => Self::SingNow { song_id: song_id()?, confirm_blacklisted },
            "cancel-start" => Self::CancelStart { start_id: sent.start_id.clone().ok_or_else(not_understood)? },
            "move-up" => Self::MoveUp { song_id: song_id()? },
            "move-down" => Self::MoveDown { song_id: song_id()? },
            "duet-voices" => Self::SetDuetVoices(duet_choice(sent.voice1_player_ids, sent.voice2_player_ids)?),
            "speed" => Self::SetSpeed(sent.value.filter(|speed| (0.5..=2.0).contains(speed)).ok_or_else(|| {
                refused(
                    "transport.speed_tip",
                    "Speed — slower to practise a song (the pitch stays the same). Back to 1× with every new song.",
                )
            })?),
            "lyrics-hiding" => {
                let step = sent.value.filter(|step| step.fract() == 0.0 && (0.0..=5.0).contains(step));
                let hiding = step.and_then(|step| LyricsHiding::from_step(step as u8));
                Self::SetLyricsHiding(hiding.ok_or_else(|| refused("sofa.hide_words", "Hide the words"))?)
            }
            "speed-round" => Self::SetSpeedRound(sent.enabled.ok_or_else(|| refused("sofa.speed_round", "Speed round"))?),
            "vocals-gain" => Self::SetVocalsGain(gain("sofa.vol_original", "Original singer")?),
            "instrumental-gain" => Self::SetInstrumentalGain(gain("sofa.vol_music", "Music")?),
            "mic-mix" => {
                let refused = || refused("transport.mix_knob", "Mix knob");
                Self::SetMicGain {
                    player_id: sent.player_id.ok_or_else(refused)?,
                    gain: mix_scale::to_gain(gain("transport.mix_knob", "Mix knob")?),
                }
            }
            "play" => Self::Play,
            "pause" => Self::Pause,
            "resume" => Self::Resume,
            "skip-lyrics" => Self::SkipToLyrics,

            "restart" => Self::Restart,
            "skip-song" => Self::SkipSong,
            "close-result" => Self::CloseResult,
            "seek-to" => Self::SeekTo(sent.value.filter(|sec| sec.is_finite()).ok_or_else(not_understood)?),
            "hide-notes" => switch(Self::HideNotes)?,
            "hide-points" => switch(Self::HidePoints)?,
            "keep" => switch(Self::Keep)?,
            "volume" => Self::SetVolume(sent.value.filter(|v| (0.0..=1.0).contains(v)).ok_or_else(not_understood)?),
            _ => return Err(not_understood()),
        })
    }
}

const MAX_PLAYERS: usize = 4;

fn duet_choice(voice1: Option<Vec<i32>>, voice2: Option<Vec<i32>>) -> Result<DuetChoice, PhoneRefused> {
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

fn refused(key: &str, english: &str) -> PhoneRefused {
    PhoneRefused::new(key, english)
}

fn song_gone() -> PhoneRefused {
    refused("transport.gone", "This song is no longer available")
}

fn players_changed() -> PhoneRefused {
    refused("transport.players_changed_assign_voices", "The players changed — assign the voices again")
}

fn not_understood() -> PhoneRefused {
    refused("transport.send_failed", "Could not send the request")
}
