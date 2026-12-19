use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::Duration;

use uk_core::playback::GameClock;

use crate::clock::MediaGameClock;
use crate::follower::ClockFollower;
use crate::frames::{FrameBus, FrameEvent, Subscription};
use crate::lock;
use crate::plan::MediaPlan;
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
type PictureTell = Arc<dyn Fn(PictureState) + Send + Sync>;

/// How long a load waits for its picture once the sound is ready. A local video is ready by then; a slower one joins the
/// song when it is, also a running one.
const PICTURE_WAIT: Duration = Duration::from_millis(1500);
/// Before the song starts, its picture plays this long from where the song begins, and then begins again.
pub const AHEAD_LOOP_SEC: f64 = 60.0;
const AHEAD_PERIOD: Duration = Duration::from_millis(200);

/// Whether the song has a picture to show: what the page needs to fade it in, or to stop waiting for it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PictureState {
    /// No song, or its picture is on its way.
    #[default]
    Waiting,
    /// The song's first frame is out: the picture is behind the page from now on.
    Shown,
    /// The song will have no picture: it has none, or it could not be opened.
    None,
}

/// What the channel's own thread passes on, one after the other.
enum Told {
    Player(PlayerEvent),
    Picture(PictureState),
}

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
    parts: Parts,
    settings: Mutex<Settings>,
    /// Asked for the device list, and nothing else. Never the song's player, which may be ending just then; and kept,
    /// because a new mpv every few seconds made slow computers stutter.
    probe: Mutex<Option<Arc<dyn MediaPlayer>>>,
    picture_tell: Arc<Mutex<Option<PictureTell>>>,
    /// Tells [`PictureState::Shown`]. Holds no part of the bus, which holds it.
    _first_frames: Subscription,
}

/// What a picture that loads after its song needs of the channel.
#[derive(Clone)]
struct Parts {
    song: Arc<Mutex<Song>>,
    song_number: Arc<AtomicU64>,
    /// The song's number and its picture's state.
    picture: Arc<Mutex<(u64, PictureState)>>,
    events: Sender<(u64, Told)>,
}

/// The players of the current song, with what belongs to them.
#[derive(Default)]
struct Song {
    plan: Option<MediaPlan>,
    clock: Option<Clock>,
    /// Also the instrumental's, when it is a file of its own.
    audio: Option<Arc<dyn MediaPlayer>>,
    visual: Option<Follower>,
    /// The picture is to run ahead of the song's start.
    ahead: bool,
    /// `play` was called once: the picture follows the clock from now on.
    started: bool,
}

struct Follower {
    // First, so that they end before their player does.
    follow: Option<ClockFollower>,
    ahead: Option<AheadLoop>,
    /// Its load has finished.
    ready: bool,
    player: Arc<dyn MediaPlayer>,
}

impl Song {
    /// Gives the separate picture its job: ahead of the song while it waits for its start, else with its clock. The sound's
    /// player is never touched here.
    fn arrange(&mut self) {
        let (Some(plan), Some(clock), Some(visual)) = (&self.plan, &self.clock, &mut self.visual) else { return };
        if !visual.ready {
            return;
        }
        let origin_sec = plan.visual.as_ref().map_or(0.0, |v| v.options.start_sec);
        if self.ahead && !self.started {
            if visual.ahead.is_none() {
                visual.follow = None;
                visual.ahead = Some(AheadLoop::start(visual.player.clone(), origin_sec));
            }
        } else if visual.follow.is_none() {
            // Back to the frame the song begins with, where it was loaded.
            if visual.ahead.take().is_some() {
                visual.player.pause();
                visual.player.seek(origin_sec);
            }
            visual.follow = Some(ClockFollower::start(visual.player.clone(), clock.clone(), plan.video_gap_sec));
        }
    }
}

/// Plays a silent picture from `origin_sec`, and from there again after [`AHEAD_LOOP_SEC`] or before its end.
struct AheadLoop {
    /// Dropping it ends the thread at once.
    stop: Option<mpsc::Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl AheadLoop {
    fn start(player: Arc<dyn MediaPlayer>, origin_sec: f64) -> Self {
        player.set_speed(1.0);
        player.play();
        let (stop, stopped) = mpsc::channel::<()>();
        let thread = std::thread::Builder::new()
            .name(format!("ahead:{}", player.name()))
            .spawn(move || {
                while stopped.recv_timeout(AHEAD_PERIOD) == Err(mpsc::RecvTimeoutError::Timeout) {
                    let end_sec = player.duration_sec().map_or(f64::MAX, |d| d - 1.0);
                    if player.position_sec() > (origin_sec + AHEAD_LOOP_SEC).min(end_sec) {
                        player.seek(origin_sec);
                    }
                }
            })
            .expect("a thread can be started");
        Self { stop: Some(stop), thread: Some(thread) }
    }
}

impl Drop for AheadLoop {
    fn drop(&mut self) {
        drop(self.stop.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Parts {
    /// A new song's picture is on its way.
    fn begin(&self, number: u64) {
        *lock(&self.picture) = (number, PictureState::Waiting);
    }

    /// Only the first word on a song's picture counts.
    fn tell(&self, number: u64, state: PictureState) {
        let mut picture = lock(&self.picture);
        if *picture == (number, PictureState::Waiting) && state != PictureState::Waiting {
            picture.1 = state;
            let _ = self.events.send((number, Told::Picture(state)));
        }
    }

    fn picture_loaded(&self, number: u64, result: Result<(), MediaError>, frames: &FrameBus) {
        let mut song = lock(&self.song);
        if self.song_number.load(Ordering::SeqCst) != number {
            return;
        }
        if result.is_err() {
            let gone = song.visual.take();
            drop(song);
            frames.set_source(None);
            // It ends after the lock is free: that takes mpv a moment.
            drop(gone);
            self.tell(number, PictureState::None);
            return;
        }
        if let Some(visual) = &mut song.visual {
            visual.ready = true;
        }
        song.arrange();
    }
}

struct Settings {
    device: String,
    device_channels: u32,
    channel_offset: u32,
    gain: f64,
    vocals_gain: f64,
    instrumental_gain: f64,
}

impl MediaChannel {
    /// `on_event` runs on a thread of the channel's own, one event after the other, and only for the current song.
    pub fn new(kind: ChannelKind, factory: Arc<dyn PlayerFactory>, on_event: impl Fn(PlayerEvent) + Send + 'static) -> Self {
        let (events, received) = channel::<(u64, Told)>();
        let song_number = Arc::new(AtomicU64::new(0));
        let current = song_number.clone();
        let picture_tell: Arc<Mutex<Option<PictureTell>>> = Arc::default();
        let tell_picture = picture_tell.clone();
        // Ends with the channel and its players, the senders.
        std::thread::Builder::new()
            .name(format!("{kind}-events"))
            .spawn(move || {
                for (song, told) in received {
                    if song != current.load(Ordering::SeqCst) {
                        continue;
                    }
                    match told {
                        Told::Player(event) => on_event(event),
                        Told::Picture(state) => {
                            let tell = lock(&tell_picture).clone();
                            if let Some(tell) = tell {
                                tell(state);
                            }
                        }
                    }
                }
            })
            .expect("a thread can be started");
        let parts = Parts { song: Arc::default(), song_number, picture: Arc::default(), events };
        let frames = FrameBus::new();
        let first = parts.clone();
        let first_frames = frames.subscribe(move |event| {
            if let FrameEvent::Frame(_) = event {
                first.tell(first.song_number.load(Ordering::SeqCst), PictureState::Shown);
            }
        });
        let settings = Settings {
            device: OutputDevice::system_default().id,
            device_channels: 2,
            channel_offset: 0,
            gain: 1.0,
            vocals_gain: 1.0,
            instrumental_gain: 1.0,
        };
        Self {
            kind,
            factory,
            frames,
            gate: Mutex::default(),
            loading: Mutex::default(),
            parts,
            settings: Mutex::new(settings),
            probe: Mutex::default(),
            picture_tell,
            _first_frames: first_frames,
        }
    }

    /// Hears [`PictureState::Shown`] and [`PictureState::None`] of each song, once, on the channel's own thread, after the
    /// events of its players that came before. Replaces the one before.
    pub fn on_picture(&self, tell: impl Fn(PictureState) + Send + Sync + 'static) {
        *lock(&self.picture_tell) = Some(Arc::new(tell));
    }

    /// The loaded song's picture: shown, none, or still waited for.
    pub fn picture(&self) -> PictureState {
        let picture = *lock(&self.parts.picture);
        if picture.0 == self.parts.song_number.load(Ordering::SeqCst) { picture.1 } else { PictureState::Waiting }
    }

    /// While the song waits for its start, its picture plays from where the song begins, silent, and after
    /// [`AHEAD_LOOP_SEC`] from there again. [`MediaChannel::play`] takes it back to that frame and starts sound and picture
    /// together; the sound's player and the clock are not touched by any of it. Only a picture of its own (a song with a
    /// sound file and a video or YouTube picture) moves; one that comes with the sound stays on its first frame. For the
    /// song that is loaded; a picture still on its way starts when it is there.
    pub fn set_picture_ahead(&self, ahead: bool) {
        let mut song = self.lock_song();
        song.ahead = ahead;
        song.arrange();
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
        let number = self.parts.song_number.load(Ordering::SeqCst);
        self.parts.begin(number);
        let events = self.parts.events.clone();
        let passed_on: PlayerEvents = Arc::new(move |event| drop(events.send((number, Told::Player(event)))));
        // Nobody waits for the picture's events: its failures come back from `load` or end up in the log.
        let kind = self.kind;
        let unheard: PlayerEvents = Arc::new(move |event| {
            if let PlayerEvent::Error(error) = event {
                log::warn!("{kind}: picture failed, the song goes on without it: {error}");
            }
        });

        let source = self.frames.new_source();
        let picture = |wanted: bool| wanted.then(|| source.clone());
        let audio = self.factory.create(&format!("{}-audio", self.kind), picture(plan.audio_role_has_video()), passed_on)?;
        let visual = plan
            .visual
            .as_ref()
            .map(|_| self.factory.create(&format!("{}-picture", self.kind), picture(true), unheard))
            .transpose()?;
        if let Some(player) = &visual {
            player.set_muted(true);
        }

        let clock: Clock = Arc::new(MediaGameClock::for_player(&audio, plan.audio_origin_sec()));
        {
            let mut settings = lock(&self.settings);
            settings.vocals_gain = plan.vocals_gain;
            settings.instrumental_gain = plan.instrumental_gain;
            let mut song = self.lock_song();
            *song = Song {
                plan: Some(plan.clone()),
                clock: Some(clock),
                audio: Some(audio.clone()),
                visual: visual.as_ref().map(|p| Follower { follow: None, ahead: None, ready: false, player: p.clone() }),
                ahead: false,
                started: false,
            };
            apply_output(&settings, &song);
            apply_volumes(&settings, &song);
        }
        // From the start of the load: the first frame, decoded while the song loads, is the one shown before it starts.
        if plan.audio_role_has_video() || visual.is_some() {
            self.frames.set_source(Some(&source));
        } else {
            self.parts.tell(number, PictureState::None);
        }

        // Both at once. When the song itself fails, the picture need not go on. When the sound is ready the song is,
        // also if its picture comes later.
        let picture_too = cancel.child();
        let (loaded, picture_loaded) = mpsc::channel::<()>();
        if let Some((player, role)) = visual.clone().zip(plan.visual.clone()) {
            let (parts, frames, cancel) = (self.parts.clone(), self.frames.clone(), picture_too.clone());
            let load = move || {
                let result = player.load(&role.source, &role.options, &cancel);
                drop(player);
                parts.picture_loaded(number, result, &frames);
                drop(loaded);
            };
            let started = std::thread::Builder::new().name(format!("{}-picture-load", self.kind)).spawn(load);
            started.map_err(|e| MediaError::new(format!("no thread: {e}")))?;
        } else {
            // Nothing to wait for.
            drop(loaded);
        }
        let sound = audio.load(&plan.audio.source, &plan.audio.options, cancel);
        if sound.is_err() {
            // The song's own player stays after a failure, so that the state says so; its picture goes. It ends after
            // the lock is free: that takes mpv a moment.
            picture_too.cancel();
            let gone = self.lock_song().visual.take();
            self.frames.set_source(None);
            drop(gone);
        } else {
            let _ = picture_loaded.recv_timeout(PICTURE_WAIT);
        }
        sound?;
        cancel.check()?;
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
        self.parts.song_number.fetch_add(1, Ordering::SeqCst);
        self.frames.set_source(None);
        let song = std::mem::take(&mut *self.lock_song());
        drop(song);
    }

    fn lock_song(&self) -> MutexGuard<'_, Song> {
        lock(&self.parts.song)
    }

    fn audio(&self) -> Option<Arc<dyn MediaPlayer>> {
        self.lock_song().audio.clone()
    }

    /// Starts the song. A picture that ran ahead is back on the song's first frame first.
    pub fn play(&self) {
        let audio = {
            let mut song = self.lock_song();
            song.started = true;
            song.arrange();
            song.audio.clone()
        };
        if let Some(audio) = audio {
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
        let mut song = self.lock_song();
        if song.ahead {
            song.ahead = false;
            song.arrange();
        }
        let Some(plan) = &song.plan else { return };
        let to = [(song.audio.as_ref(), plan.audio_origin_sec()), (song.visual.as_ref().map(|f| &f.player), plan.video_gap_sec)];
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
        self.audio().is_some_and(|audio| audio.has_second_audio())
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
    if let Some(audio) = &song.audio {
        audio.set_audio_device(&settings.device);
        audio.set_channel_routing(settings.device_channels, settings.channel_offset);
    }
}

fn apply_volumes(settings: &Settings, song: &Song) {
    if let Some(audio) = &song.audio {
        audio.set_volume(settings.gain);
        // `audio_path` is the vocals when there is an instrumental.
        audio.set_mix(settings.vocals_gain, settings.instrumental_gain);
    }
}
