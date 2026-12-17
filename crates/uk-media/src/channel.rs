use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};

use uk_core::playback::GameClock;

use crate::clock::MediaGameClock;
use crate::follower::ClockFollower;
use crate::frames::FrameBus;
use crate::lock;
use crate::plan::{AudioTrack, MediaPlan, MediaRole};
use crate::player::{MediaPlayer, PlayerEvent, PlayerEvents, PlayerFactory};
use crate::types::{Cancel, MediaError, MediaState, OutputDevice};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelKind {
    Game,
    Preview,
    Background,
}

impl fmt::Display for ChannelKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Game => "game",
            Self::Preview => "preview",
            Self::Background => "background",
        })
    }
}

type Clock = Arc<dyn GameClock + Send + Sync>;

/// One output path: the game's speakers, the DJ's headphones or the background music. It owns the players of its song,
/// the output device, the volume, the level, the [`FrameBus`] of its video and the song's clock. It lives as long as
/// the app; the players are new for every song.
///
/// [`MediaChannel::load`] and [`MediaChannel::unload`] wait for mpv (and for YouTube), so they belong on a thread of
/// their own. Everything else returns at once.
pub struct MediaChannel {
    kind: ChannelKind,
    factory: Arc<dyn PlayerFactory>,
    frames: FrameBus,
    /// Held during a load or an unload.
    gate: Mutex<()>,
    /// The running load's switch.
    loading: Mutex<Cancel>,
    song: Mutex<Song>,
    settings: Mutex<Settings>,
    /// Asked for the device list, and nothing else. Never the song's player, which may be ending just then; and kept,
    /// because a new mpv every few seconds made slow computers stutter.
    probe: Mutex<Option<Arc<dyn MediaPlayer>>>,
    events: Mutex<Sender<(u64, PlayerEvent)>>,
    song_number: Arc<AtomicU64>,
}

/// The players of the current song, with what belongs to them.
#[derive(Default)]
struct Song {
    plan: Option<MediaPlan>,
    clock: Option<Clock>,
    audio: Option<Arc<dyn MediaPlayer>>,
    secondary: Option<Follower>,
    visual: Option<Follower>,
}

struct Follower {
    // First, so that it ends before its player does.
    follow: Option<ClockFollower>,
    player: Arc<dyn MediaPlayer>,
}

struct Settings {
    device: String,
    device_channels: u32,
    channel_offset: u32,
    gain: f64,
    vocals_gain: f64,
    instrumental_gain: f64,
}

impl Settings {
    fn track_gain(&self, track: AudioTrack) -> f64 {
        match track {
            AudioTrack::Vocals => self.vocals_gain,
            AudioTrack::Instrumental => self.instrumental_gain,
        }
    }

    /// mpv's volume is cubic. The two faders of a mix are to scale the amplitude, so the curve is undone for them.
    fn volume(&self, track: Option<AudioTrack>) -> f64 {
        self.gain * track.map_or(1.0, |track| self.track_gain(track).cbrt())
    }
}

impl MediaChannel {
    /// `on_event` runs on a thread of the channel's own, one event after the other, and only for the current song.
    pub fn new(kind: ChannelKind, factory: Arc<dyn PlayerFactory>, on_event: impl Fn(PlayerEvent) + Send + 'static) -> Self {
        let (events, received) = channel::<(u64, PlayerEvent)>();
        let song_number = Arc::new(AtomicU64::new(0));
        let current = song_number.clone();
        // Ends with the channel and its players, the senders.
        std::thread::Builder::new()
            .name(format!("{kind}-events"))
            .spawn(move || {
                for (song, event) in received {
                    if song == current.load(Ordering::SeqCst) {
                        on_event(event);
                    }
                }
            })
            .expect("a thread can be started");
        let settings = Settings {
            device: OutputDevice::system_default().id,
            device_channels: 2,
            channel_offset: 0,
            gain: 1.0,
            vocals_gain: 1.0,
            instrumental_gain: 0.0,
        };
        Self {
            kind,
            factory,
            frames: FrameBus::new(),
            gate: Mutex::default(),
            loading: Mutex::default(),
            song: Mutex::default(),
            settings: Mutex::new(settings),
            probe: Mutex::default(),
            events: Mutex::new(events),
            song_number,
        }
    }

    pub fn kind(&self) -> ChannelKind {
        self.kind
    }

    /// The video of the current song, from whichever player has it. Windows subscribe once and stay.
    pub fn frames(&self) -> &FrameBus {
        &self.frames
    }

    /// Opens a song, paused, in place of the current one. Returns when all its players are ready. A load that is still
    /// running ends with [`MediaError::Cancelled`].
    pub fn load(&self, plan: MediaPlan, cancel: &Cancel) -> Result<(), MediaError> {
        let cancel = cancel.child();
        std::mem::replace(&mut *lock(&self.loading), cancel.clone()).cancel();
        let _gate = lock(&self.gate);
        self.unload_now();
        cancel.check()?;
        let visual = plan.visual.as_ref().map_or(String::new(), |v| format!(", picture {}", v.source));
        log::info!("{}: case {}, sound {}{visual}", self.kind, plan.case, plan.audio.source);

        let result = self.load_players(&plan, &cancel);
        if result == Err(MediaError::Cancelled) {
            self.unload_now();
        }
        result
    }

    fn load_players(&self, plan: &MediaPlan, cancel: &Cancel) -> Result<(), MediaError> {
        let number = self.song_number.load(Ordering::SeqCst);
        let events = lock(&self.events).clone();
        let passed_on: PlayerEvents = Arc::new(move |event| drop(events.send((number, event))));
        // Nobody waits for the others' events: their failures come back from `load` or end up in the log.
        let unheard = |what: &'static str, kind: ChannelKind| -> PlayerEvents {
            Arc::new(move |event| {
                if let PlayerEvent::Error(error) = event {
                    log::warn!("{kind}: {what} failed, the song goes on without it: {error}");
                }
            })
        };

        let source = self.frames.new_source();
        let picture = |wanted: bool| wanted.then(|| source.clone());
        let audio = self.factory.create(&format!("{}-audio", self.kind), picture(plan.audio_role_has_video()), passed_on)?;
        let extra = |name: &'static str, video: bool| {
            self.factory.create(&format!("{}-{name}", self.kind), picture(video), unheard(name, self.kind))
        };
        let secondary = plan.secondary_audio.as_ref().map(|_| extra("second-audio", false)).transpose()?;
        let visual = plan.visual.as_ref().map(|_| extra("picture", true)).transpose()?;
        if let Some(player) = &visual {
            player.set_muted(true);
        }

        let clock: Clock = Arc::new(MediaGameClock::for_player(&audio, plan.audio_origin_sec()));
        {
            let mut settings = lock(&self.settings);
            settings.vocals_gain = plan.vocals_gain;
            settings.instrumental_gain = plan.instrumental_gain;
            let mut song = lock(&self.song);
            *song = Song {
                plan: Some(plan.clone()),
                clock: Some(clock.clone()),
                audio: Some(audio.clone()),
                secondary: secondary.as_ref().map(|p| Follower { follow: None, player: p.clone() }),
                visual: visual.as_ref().map(|p| Follower { follow: None, player: p.clone() }),
            };
            apply_output(&settings, &song);
            apply_volumes(&settings, &song);
        }

        // All at once. When the song itself fails, the others need not go on.
        let others = cancel.child();
        let load_other = |player: &Option<Arc<dyn MediaPlayer>>, role: &Option<MediaRole>| {
            player.as_ref().zip(role.as_ref()).map(|(player, role)| player.load(&role.source, &role.options, &others))
        };
        let (sound, second, shown) = std::thread::scope(|scope| {
            let second = scope.spawn(|| load_other(&secondary, &plan.secondary_audio));
            let shown = scope.spawn(|| load_other(&visual, &plan.visual));
            let sound = audio.load(&plan.audio.source, &plan.audio.options, cancel);
            if sound.is_err() {
                others.cancel();
            }
            let joined = "a player's load does not panic";
            (sound, second.join().expect(joined), shown.join().expect(joined))
        });

        // The song's own player stays after a failure, so that the state says so; what failed beside it goes. It ends
        // after the locks are free: that takes mpv a moment.
        let gone = {
            let settings = lock(&self.settings);
            let mut song = self.lock_song();
            let failed = |other: &Option<Result<(), MediaError>>| sound.is_err() || matches!(other, Some(Err(_)));
            let second = if failed(&second) { song.secondary.take() } else { None };
            let visual = if failed(&shown) { song.visual.take() } else { None };
            apply_volumes(&settings, &song);
            (second, visual)
        };
        drop(gone);
        sound?;
        cancel.check()?;

        let mut song = self.lock_song();
        if plan.audio_role_has_video() || song.visual.is_some() {
            self.frames.set_source(Some(&source));
        }
        let follow = |follower: &mut Option<Follower>, offset_sec: f64| {
            if let Some(f) = follower {
                f.follow = Some(ClockFollower::start(f.player.clone(), clock.clone(), offset_sec));
            }
        };
        follow(&mut song.secondary, 0.0);
        follow(&mut song.visual, plan.video_gap_sec);
        Ok(())
    }

    /// Closes the song and waits until its players have ended. A load that is still running is cancelled.
    pub fn unload(&self) {
        lock(&self.loading).cancel();
        let _gate = lock(&self.gate);
        self.unload_now();
    }

    fn unload_now(&self) {
        // First: nothing of the old song is told from here on.
        self.song_number.fetch_add(1, Ordering::SeqCst);
        self.frames.set_source(None);
        let song = std::mem::take(&mut *self.lock_song());
        drop(song);
    }

    fn lock_song(&self) -> MutexGuard<'_, Song> {
        lock(&self.song)
    }

    fn audio(&self) -> Option<Arc<dyn MediaPlayer>> {
        self.lock_song().audio.clone()
    }

    pub fn play(&self) {
        if let Some(audio) = self.audio() {
            audio.play();
        }
    }

    pub fn pause(&self) {
        if let Some(audio) = self.audio() {
            audio.pause();
        }
    }

    /// In game time.
    pub fn seek(&self, game_time_sec: f64) {
        let song = self.lock_song();
        let Some(plan) = &song.plan else { return };
        let to = [
            (song.audio.as_ref(), plan.audio_origin_sec()),
            (song.secondary.as_ref().map(|f| &f.player), 0.0),
            (song.visual.as_ref().map(|f| &f.player), plan.video_gap_sec),
        ];
        for (player, offset_sec) in to {
            if let Some(player) = player {
                player.seek(game_time_sec + offset_sec);
            }
        }
    }

    pub fn plan(&self) -> Option<MediaPlan> {
        self.lock_song().plan.clone()
    }

    /// The time of the loaded song. One that is kept after its song stands still.
    pub fn clock(&self) -> Option<Clock> {
        self.lock_song().clock.clone()
    }

    pub fn state(&self) -> MediaState {
        self.audio().map_or(MediaState::Idle, |audio| audio.state())
    }

    /// Inside the file, not game time.
    pub fn position_sec(&self) -> f64 {
        self.audio().map_or(0.0, |audio| audio.position_sec())
    }

    pub fn duration_sec(&self) -> Option<f64> {
        self.audio()?.duration_sec()
    }

    /// How fast the song plays; the pitch stays. Clock and picture go along.
    pub fn speed(&self) -> f64 {
        self.audio().map_or(1.0, |audio| audio.speed())
    }

    pub fn set_speed(&self, speed: f64) {
        if let Some(audio) = self.audio() {
            audio.set_speed(speed);
        }
    }

    /// The song's loudness now, 0–1 (RMS), before the volume. `uk_core::playback::mpv_amplitude` turns the volume into a
    /// factor for it.
    pub fn level_rms(&self) -> f64 {
        self.audio().map_or(0.0, |audio| audio.level_rms())
    }

    /// Vocals and instrumental are separate files, and both are playing.
    pub fn has_separate_tracks(&self) -> bool {
        self.lock_song().secondary.is_some()
    }

    /// How far the song's clock is ahead of the sound, in seconds. 0 while nothing plays.
    pub fn clock_drift_sec(&self) -> f64 {
        let (clock, plan) = (self.clock(), self.plan());
        let (Some(audio), Some(clock), Some(plan)) = (self.audio(), clock, plan) else { return 0.0 };
        if audio.state() != MediaState::Playing {
            return 0.0;
        }
        clock.position_sec() - (audio.report().now_sec(audio.speed()) - plan.audio_origin_sec())
    }

    /// How far the picture is from the sound, in seconds.
    pub fn visual_drift_sec(&self) -> f64 {
        let song = self.lock_song();
        song.visual.as_ref().and_then(|v| v.follow.as_ref()).map_or(0.0, ClockFollower::last_drift_sec)
    }

    /// The output and its stereo pair, for the current song and those after it. `device_channels` is what the output has
    /// (2 for ordinary ones), `channel_offset` the pair's first channel (0 is 1–2, 2 is 3–4).
    pub fn set_routing(&self, device: &str, device_channels: u32, channel_offset: u32) {
        let mut settings = lock(&self.settings);
        settings.device = if device.is_empty() { OutputDevice::system_default().id } else { device.into() };
        settings.device_channels = device_channels.max(2);
        settings.channel_offset = channel_offset.min(settings.device_channels - 2);
        log::info!(
            "{}: output {}, channels {}–{} of {}",
            self.kind,
            settings.device,
            settings.channel_offset + 1,
            settings.channel_offset + 2,
            settings.device_channels
        );
        apply_output(&settings, &self.lock_song());
    }

    pub fn device(&self) -> String {
        lock(&self.settings).device.clone()
    }

    pub fn gain(&self) -> f64 {
        lock(&self.settings).gain
    }

    /// 0–1.
    pub fn set_gain(&self, gain: f64) {
        self.set_volumes(|s| s.gain = gain.clamp(0.0, 1.0));
    }

    /// The two faders of a song with separate tracks, 0–1, linear. Every load sets them from its plan.
    pub fn track_gains(&self) -> (f64, f64) {
        let settings = lock(&self.settings);
        (settings.vocals_gain, settings.instrumental_gain)
    }

    pub fn set_track_gains(&self, vocals: f64, instrumental: f64) {
        self.set_volumes(|s| (s.vocals_gain, s.instrumental_gain) = (vocals.clamp(0.0, 1.0), instrumental.clamp(0.0, 1.0)));
    }

    fn set_volumes(&self, change: impl FnOnce(&mut Settings)) {
        let mut settings = lock(&self.settings);
        change(&mut settings);
        apply_volumes(&settings, &self.lock_song());
    }

    /// The outputs to offer, the system default first. mpv keeps the list current as devices come and go.
    pub fn list_audio_devices(&self) -> Vec<OutputDevice> {
        let mut probe = lock(&self.probe);
        if probe.is_none() {
            match self.factory.create(&format!("{}-probe", self.kind), None, Arc::new(|_| {})) {
                Ok(player) => *probe = Some(player),
                Err(error) => {
                    log::error!("{}: no device list: {error}", self.kind);
                    return vec![OutputDevice::system_default()];
                }
            }
        }
        probe.as_ref().map_or_else(Vec::new, |probe| probe.list_audio_devices())
    }
}

impl Drop for MediaChannel {
    fn drop(&mut self) {
        self.unload();
    }
}

/// Locks are taken in this order everywhere: settings, then song.
fn apply_output(settings: &Settings, song: &Song) {
    for player in song.audio.iter().chain(song.secondary.as_ref().map(|f| &f.player)) {
        player.set_audio_device(&settings.device);
        player.set_channel_routing(settings.device_channels, settings.channel_offset);
    }
}

fn apply_volumes(settings: &Settings, song: &Song) {
    // `audio_path` is the vocals when there is an instrumental.
    let mixed = song.secondary.is_some().then_some(AudioTrack::Vocals);
    if let Some(audio) = &song.audio {
        audio.set_volume(settings.volume(mixed));
    }
    if let Some(second) = &song.secondary {
        second.player.set_volume(settings.volume(Some(AudioTrack::Instrumental)));
    }
}
