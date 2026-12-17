use std::collections::VecDeque;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::api::{self, Event, EventEnd, EventLog, EventProperty, Handle, RenderParam, api, c, check, error_text, string};
use super::{api as names, stream};
use crate::frames::{FrameSource, target_size};
use crate::lock;
use crate::outputs;
use crate::player::{MediaPlayer, PlayerEvent, PlayerEvents, Report, TOO_SLOW};
use crate::sound_position::SoundPosition;
use crate::types::{Cancel, LoadOptions, MediaError, MediaSource, MediaState, OutputDevice};
use crate::youtube::YouTubeResolver;
use crate::youtube::reader::{SCHEME, SongStreams};

/// Below this much cached media a YouTube song is not ready: it could stall at once.
const READY_CACHE_SEC: f64 = 2.0;
/// When the cache never gets there (a short clip, a slow server), start anyway after this.
const READY_TIMEOUT: Duration = Duration::from_secs(8);
/// Nothing of the song after this long: the load gives up instead of blocking the player for every other song.
const LOAD_TIMEOUT: Duration = Duration::from_secs(60);
/// Plenty for a level bar.
const METER_PERIOD: Duration = Duration::from_millis(50);
const LOG_LINES: usize = 25;
/// A report gets no older than this: when the next one is late, something holds the player up.
const LONGEST_REPORT_GAP: Duration = Duration::from_millis(150);
/// RMS per channel; `reset=1` gives values per frame. Its metadata does not notify reliably, so it is polled.
const METER: &str = "@meter:lavfi=[astats=metadata=1:reset=1:measure_overall=none:measure_perchannel=RMS_level]";
/// Two sound files as one of four channels. Only here are they in step to the sample: two players begin some 10 to 60 ms
/// apart. The second one may be shorter; the end of the first one is the end.
const JOIN: &str = "[aid1]aformat=channel_layouts=stereo[a];[aid2]aformat=channel_layouts=stereo,apad[b];\
                    [a][b]join=inputs=2:channel_layout=4.0:map=0.0-FL|0.1-FR|1.0-FC|1.1-BC[ao]";
/// A new volume in the mix is reached in this many steps of [`MIX_STEP_SAMPLES`], about 23 ms: at once, it clicks.
const MIX_STEPS: u32 = 16;
const MIX_STEP_SAMPLES: u32 = 64;

/// [`MediaPlayer`] over one libmpv instance. Threads: the callers', mpv's events, and for video the drawing.
pub struct MpvPlayer {
    mpv: Mpv,
    shared: Arc<Shared>,
    youtube: YouTubeResolver,
    has_picture: bool,
    settings: Mutex<Settings>,
    /// The current load's switch: another load or an unload turns it off.
    loading: Mutex<Cancel>,
    picture: Handle,
    event_thread: Option<JoinHandle<()>>,
    render_thread: Option<JoinHandle<()>>,
}

// SAFETY: libmpv's functions may be called from any thread. `picture` is used by the drawing thread only, and by `drop`
// after that thread has ended.
unsafe impl Send for MpvPlayer {}
unsafe impl Sync for MpvPlayer {}

struct Settings {
    volume: f64,
    device: String,
    wants_sound: bool,
    /// How many channels the output has, and which is the first of ours.
    routing: (u32, u32),
    has_second: bool,
    mix: (f64, f64),
    /// What [`MpvPlayer::write_filters`] wrote. A jump puts mpv's filter back to it.
    written_mix: (f64, f64),
}

impl Settings {
    fn filters(&self) -> String {
        let mut filters = vec![];
        if self.has_second {
            let (first, second) = self.mix;
            filters.push(format!(
                "@mix:lavfi=[asetnsamples={MIX_STEP_SAMPLES}:p=0,asplit[a][b];\
                 [a]pan=stereo|c0=c0|c1=c1,volume@first={first:.4}:eval=frame[c];\
                 [b]pan=stereo|c0=c2|c1=c3,volume@second={second:.4}:eval=frame[d];\
                 [c][d]amix=inputs=2:normalize=0]"
            ));
        }
        // Before the route, so that it sees the stereo signal.
        filters.push(METER.into());
        let (total, left) = self.routing;
        if total > 2 {
            filters.push(format!("@route:lavfi=[pan={total}c|c{left}=c0|c{}=c1]", left + 1));
        }
        filters.join(",")
    }
}

/// What mpv's threads and the callers share.
struct Shared {
    name: String,
    events: PlayerEvents,
    position: Mutex<Position>,
    /// For a song with picture and sound in this player; `None`: mpv's own time is right.
    by_the_sound: Mutex<Option<SoundPosition>>,
    speed: AtomicF64,
    level: AtomicF64,
    width: AtomicI64,
    height: AtomicI64,
    /// The loaded song's, if it is YouTube's. Locked after `status`, never before it.
    streams: Mutex<Option<SongStreams>>,
    status: Mutex<Status>,
    changed: Condvar,
    stop: AtomicBool,
    draw: Signal,
}

/// mpv's last report and when it came.
#[derive(Clone, Copy)]
struct Position {
    sec: f64,
    at: Instant,
}

#[derive(Default)]
struct Status {
    state: MediaState,
    /// The load in progress, and how it ended. Its number tells an older load that it was replaced.
    load_number: u64,
    loading: bool,
    outcome: Option<Result<(), MediaError>>,
    /// mpv began with this load's file: whatever came before belongs to the file it replaced.
    file_started: bool,
    file_loaded: bool,
    played: bool,
    paused: bool,
    /// Until the first picture or sound of the new place.
    seeking: bool,
    waits_for_cache: bool,
    network: bool,
    duration_sec: Option<f64>,
    cache_sec: f64,
    /// mpv's warnings since the load, for the details of an error.
    log: VecDeque<String>,
}

#[derive(Default)]
struct AtomicF64(AtomicU64);

impl AtomicF64 {
    fn new(value: f64) -> Self {
        Self(AtomicU64::new(value.to_bits()))
    }

    fn get(&self) -> f64 {
        f64::from_bits(self.0.load(Ordering::Relaxed))
    }

    fn set(&self, value: f64) {
        self.0.store(value.to_bits(), Ordering::Relaxed);
    }
}

#[derive(Default)]
struct Signal(Mutex<bool>, Condvar);

impl Signal {
    fn set(&self) {
        *lock(&self.0) = true;
        self.1.notify_one();
    }

    fn wait(&self, at_most: Duration) {
        let set = lock(&self.0);
        let (mut set, _) = self.1.wait_timeout_while(set, at_most, |set| !*set).unwrap_or_else(PoisonError::into_inner);
        *set = false;
    }
}

/// The instance, with the calls that log what mpv refuses.
#[derive(Clone)]
struct Mpv {
    handle: Handle,
    name: Arc<str>,
}

// SAFETY: libmpv's functions may be called from any thread.
unsafe impl Send for Mpv {}

impl Mpv {
    fn set(&self, name: &str, value: &str) {
        // SAFETY: a live instance and two C strings.
        let code = unsafe { (api().mpv_set_property_string)(self.handle, c(name).as_ptr(), c(value).as_ptr()) };
        if code < 0 {
            log::warn!("{}: set {name}={value} failed: {}", self.name, error_text(code));
        }
    }

    fn get(&self, name: &str) -> Option<String> {
        // SAFETY: as above; the answer is copied, then given back.
        unsafe {
            let value = (api().mpv_get_property_string)(self.handle, c(name).as_ptr());
            (!value.is_null()).then(|| {
                let text = string(value);
                (api().mpv_free)(value.cast());
                text
            })
        }
    }

    /// Where the sound is that is heard now; `None` while mpv does not know.
    fn sound_sec(&self) -> Option<f64> {
        let mut sec = 0.0f64;
        // SAFETY: a live instance, a C string, and a place for the number that the format says.
        let code =
            unsafe { (api().mpv_get_property)(self.handle, c"audio-pts".as_ptr(), names::format::DOUBLE, (&raw mut sec).cast()) };
        (code >= 0).then_some(sec)
    }

    /// Without waiting; a refusal is logged from the reply.
    fn set_number_later(&self, name: &str, mut value: f64) {
        let value: *mut f64 = &mut value;
        // SAFETY: mpv copies the value before it returns.
        unsafe { (api().mpv_set_property_async)(self.handle, 0, c(name).as_ptr(), names::format::DOUBLE, value.cast()) };
    }

    fn command(&self, arguments: &[&str]) -> Result<(), MediaError> {
        let texts: Vec<CString> = arguments.iter().map(|a| c(a)).collect();
        let pointers: Vec<*const c_char> = texts.iter().map(|t| t.as_ptr()).chain([null()]).collect();
        // SAFETY: C strings with a null at the end, alive during the call.
        check(unsafe { (api().mpv_command)(self.handle, pointers.as_ptr()) }, arguments[0])
            .inspect_err(|e| log::warn!("{}: {e}", self.name))
    }
}

impl MpvPlayer {
    pub(super) fn new(
        name: &str,
        picture: Option<FrameSource>,
        events: PlayerEvents,
        youtube: YouTubeResolver,
    ) -> Result<Self, MediaError> {
        api::ensure_c_numbers();
        // SAFETY: no arguments.
        let handle = unsafe { (api().mpv_create)() };
        if handle.is_null() {
            return Err(MediaError::new("mpv_create failed"));
        }
        let shared = Arc::new(Shared {
            name: name.into(),
            events,
            position: Mutex::new(Position { sec: 0.0, at: Instant::now() }),
            by_the_sound: Mutex::default(),
            speed: AtomicF64::new(1.0),
            level: AtomicF64::default(),
            width: AtomicI64::new(0),
            height: AtomicI64::new(0),
            streams: Mutex::default(),
            status: Mutex::new(Status { paused: true, ..Default::default() }),
            changed: Condvar::new(),
            stop: AtomicBool::new(false),
            draw: Signal::default(),
        });
        // From here on `drop` cleans up.
        let mut player = Self {
            mpv: Mpv { handle, name: name.into() },
            shared,
            youtube,
            has_picture: picture.is_some(),
            settings: Mutex::new(Settings {
                volume: 1.0,
                device: "auto".into(),
                wants_sound: false,
                routing: (2, 0),
                has_second: false,
                mix: (1.0, 1.0),
                written_mix: (1.0, 1.0),
            }),
            loading: Mutex::default(),
            picture: null_mut(),
            event_thread: None,
            render_thread: None,
        };
        player.start(picture)?;
        Ok(player)
    }

    fn start(&mut self, picture: Option<FrameSource>) -> Result<(), MediaError> {
        let handle = self.mpv.handle;
        for (name, value) in [
            ("terminal", "no"),
            ("osc", "no"),
            ("input-default-bindings", "no"),
            ("input-vo-keyboard", "no"),
            ("idle", "yes"),
            ("keep-open", "no"),
            ("hwdec", "auto-safe"),
            ("vo", if self.has_picture { "libmpv" } else { "null" }),
            ("audio-client-name", "Ultimate Karaoke"),
            // YouTube is ours (`crate::youtube`).
            ("ytdl", "no"),
            // Loaded paused, so that nothing is heard before `play`.
            ("pause", "yes"),
        ] {
            // SAFETY: a live instance and two C strings.
            let code = unsafe { (api().mpv_set_option_string)(handle, c(name).as_ptr(), c(value).as_ptr()) };
            check(code, &format!("option {name}={value}"))?;
        }
        // SAFETY: the options are set.
        check(unsafe { (api().mpv_initialize)(handle) }, "mpv_initialize")?;
        // SAFETY: C strings, and a function with the type mpv wants.
        unsafe {
            (api().mpv_request_log_messages)(handle, c"warn".as_ptr());
            let code = (api().mpv_stream_cb_add_ro)(handle, c(SCHEME).as_ptr(), null_mut(), stream::open);
            check(code, "mpv_stream_cb_add_ro")?;
        }
        for (name, format) in [
            ("time-pos", names::format::DOUBLE),
            ("duration", names::format::DOUBLE),
            ("pause", names::format::FLAG),
            ("paused-for-cache", names::format::FLAG),
            ("demuxer-cache-duration", names::format::DOUBLE),
            ("dwidth", names::format::INT64),
            ("dheight", names::format::INT64),
        ] {
            // SAFETY: a live instance and a C string.
            check(unsafe { (api().mpv_observe_property)(handle, 0, c(name).as_ptr(), format) }, name)?;
        }
        self.set_channel_routing(2, 0);

        let (mpv, shared) = (self.mpv.clone(), self.shared.clone());
        self.event_thread = Some(thread(format!("mpv-events:{}", mpv.name), move || event_loop(mpv, shared))?);

        if let Some(source) = picture {
            let mut parameters = [
                RenderParam { kind: names::render::API_TYPE, data: c"sw".as_ptr().cast_mut().cast() },
                RenderParam { kind: names::render::END, data: null_mut() },
            ];
            // SAFETY: a list with an end, and a place for the result.
            let code = unsafe { (api().mpv_render_context_create)(&mut self.picture, handle, parameters.as_mut_ptr()) };
            check(code, "mpv_render_context_create")?;
            let shared = Arc::as_ptr(&self.shared).cast_mut().cast();
            // SAFETY: `drop` removes the callback before `shared` goes.
            unsafe { (api().mpv_render_context_set_update_callback)(self.picture, Some(on_update), shared) };
            let (context, shared) = (Context(self.picture), self.shared.clone());
            let name = format!("mpv-draw:{}", self.mpv.name);
            self.render_thread = Some(thread(name, move || render_loop(context, shared, source))?);
        }
        Ok(())
    }

    fn open(&self, source: &MediaSource, options: &LoadOptions, cancel: &Cancel) -> Result<(), MediaError> {
        let result = self.open_with(options.second_audio.as_deref(), source, options, cancel);
        let (Some(second), Err(MediaError::Failed(why))) = (&options.second_audio, &result) else { return result };
        // mpv opens both or nothing, and does not say which of them it was.
        log::warn!("{}: not with {}, now without it: {why}", self.mpv.name, MediaSource::file(second));
        lock(&self.shared.status).log.clear();
        self.open_with(None, source, options, cancel)
    }

    /// Asks mpv for the file and waits for its verdict.
    fn open_with(
        &self,
        second: Option<&Path>,
        source: &MediaSource,
        options: &LoadOptions,
        cancel: &Cancel,
    ) -> Result<(), MediaError> {
        let yes_no = |wanted| if wanted { "auto" } else { "no" };
        let seconds = |at: Option<f64>| at.map_or("none".into(), |at| format!("{at:.3}"));
        let picture = options.video && self.has_picture;
        self.mpv.set("pause", "yes");
        self.mpv.set("vid", yes_no(picture));
        self.mpv.set("aid", yes_no(options.audio));
        self.mpv.set("start", &seconds(Some(options.start_sec).filter(|s| *s > 0.0)));
        self.mpv.set("end", &seconds(options.end_sec));
        self.set_speed(1.0);
        self.set_volume(self.volume());
        self.mpv.command(&["change-list", "audio-files", "clr", ""])?;
        if let Some(second) = second {
            self.mpv.command(&["change-list", "audio-files", "append", &second.to_string_lossy()])?;
        }
        self.mpv.set("lavfi-complex", if second.is_some() { JOIN } else { "" });
        {
            let mut settings = lock(&self.settings);
            settings.has_second = second.is_some();
            self.write_filters(&mut settings);
        }

        let address = match source {
            MediaSource::LocalFile(path) => path.to_string_lossy().into_owned(),
            MediaSource::YouTube(id) => {
                let wanted = LoadOptions { video: picture, ..options.clone() };
                let streams = SongStreams::open(&self.youtube, id, &wanted, cancel)?;
                let first = streams.video.as_ref().or(streams.audio.as_ref()).map(|s| s.address());
                // A second track, not an EDL as in Ultrastar DJ: from inside one mpv does not call our reader.
                if let (Some(_), Some(audio)) = (&streams.video, &streams.audio) {
                    self.mpv.command(&["change-list", "audio-files", "append", &audio.address()])?;
                }
                *lock(&self.shared.streams) = Some(streams);
                first.unwrap_or_default()
            }
        };
        // mpv does not take our own protocol for the network, so it has to be told to read ahead.
        self.mpv.set("cache", if matches!(source, MediaSource::YouTube(_)) { "yes" } else { "auto" });
        cancel.check()?;
        self.mpv.command(&["loadfile", &address, "replace"])?;
        self.wait_for_load(cancel)
    }

    fn wait_for_load(&self, cancel: &Cancel) -> Result<(), MediaError> {
        let start = Instant::now();
        let mut status = lock(&self.shared.status);
        loop {
            if let Some(outcome) = status.outcome.take() {
                return outcome;
            }
            cancel.check()?;
            if status.file_loaded && start.elapsed() > READY_TIMEOUT {
                let cache = status.cache_sec;
                log::warn!("{}: only {cache:.1} s cached after {READY_TIMEOUT:?}, starting anyway", self.mpv.name);
                return Ok(());
            }
            if start.elapsed() > LOAD_TIMEOUT {
                return Err(MediaError::new(TOO_SLOW));
            }
            let woken = self.shared.changed.wait_timeout(status, Duration::from_millis(50));
            status = woken.unwrap_or_else(PoisonError::into_inner).0;
        }
    }

    fn write_filters(&self, settings: &mut Settings) {
        self.mpv.set("af", &settings.filters());
        settings.written_mix = settings.mix;
    }

    /// Before mpv makes its filters anew.
    fn keep_mix(&self) {
        let mut settings = lock(&self.settings);
        if settings.has_second && settings.written_mix != settings.mix {
            self.write_filters(&mut settings);
        }
    }

    fn close(&self) {
        let _ = self.mpv.command(&["stop"]);
        *lock(&self.shared.streams) = None;
        self.shared.set_position(0.0);
    }
}

fn thread(name: String, run: impl FnOnce() + Send + 'static) -> Result<JoinHandle<()>, MediaError> {
    std::thread::Builder::new().name(name).spawn(run).map_err(|e| MediaError::new(format!("no thread: {e}")))
}

impl MediaPlayer for MpvPlayer {
    fn name(&self) -> &str {
        &self.mpv.name
    }

    fn load(&self, source: &MediaSource, options: &LoadOptions, cancel: &Cancel) -> Result<(), MediaError> {
        let cancel = cancel.child();
        std::mem::replace(&mut *lock(&self.loading), cancel.clone()).cancel();
        lock(&self.settings).wants_sound = options.audio;
        self.shared.set_position(0.0);
        let has_both = options.audio && options.video && self.has_picture;
        *lock(&self.shared.by_the_sound) = has_both.then(SoundPosition::default);
        let number = {
            let mut status = lock(&self.shared.status);
            let was = std::mem::take(&mut *status);
            let network = matches!(source, MediaSource::YouTube(_));
            let number = was.load_number + 1;
            *status =
                Status { state: was.state, load_number: number, loading: true, paused: true, network, ..Default::default() };
            self.shared.set_state(&mut status, MediaState::Loading);
            number
        };
        log::info!(
            "{}: loading {source} (audio: {}, video: {}, start: {:.2} s)",
            self.mpv.name,
            options.audio,
            options.video && self.has_picture,
            options.start_sec
        );

        let result = self.open(source, options, &cancel);

        let mut status = lock(&self.shared.status);
        if status.load_number != number {
            return Err(MediaError::Cancelled);
        }
        status.loading = false;
        status.outcome = None;
        match &result {
            Ok(()) => self.shared.recompute(&mut status),
            Err(error) => {
                status.file_loaded = false;
                let state = if *error == MediaError::Cancelled { MediaState::Idle } else { MediaState::Error };
                self.shared.set_state(&mut status, state);
                drop(status);
                self.close();
                if let MediaError::Failed(message) = error {
                    log::error!("{}: {message}", self.mpv.name);
                    (self.shared.events)(PlayerEvent::Error(message.clone()));
                }
            }
        }
        result
    }

    fn play(&self) {
        lock(&self.shared.status).played = true;
        self.mpv.set("pause", "no");
    }

    fn pause(&self) {
        self.mpv.set("pause", "yes");
    }

    fn unload(&self) {
        lock(&self.loading).cancel();
        self.close();
        let mut status = lock(&self.shared.status);
        status.load_number += 1;
        status.loading = false;
        status.file_started = false;
        status.file_loaded = false;
        status.played = false;
        status.seeking = false;
        self.shared.set_state(&mut status, MediaState::Idle);
    }

    /// The position is the new one at once. mpv reports the old one for a moment longer, and the clock and whoever
    /// follows it would go back there.
    fn seek(&self, position_sec: f64) {
        if !lock(&self.shared.status).file_loaded {
            return;
        }
        self.shared.update(|s| s.seeking = true);
        self.shared.set_position(position_sec.max(0.0));
        self.keep_mix();
        if self.mpv.command(&["seek", &format!("{position_sec:.3}"), "absolute"]).is_err() {
            self.shared.update(|s| s.seeking = false);
        }
    }

    fn position_sec(&self) -> f64 {
        lock(&self.shared.position).sec
    }

    fn report(&self) -> Report {
        let last = *lock(&self.shared.position);
        Report { position_sec: last.sec, age_sec: last.at.elapsed().min(LONGEST_REPORT_GAP).as_secs_f64() }
    }

    fn duration_sec(&self) -> Option<f64> {
        lock(&self.shared.status).duration_sec
    }

    fn state(&self) -> MediaState {
        lock(&self.shared.status).state
    }

    fn volume(&self) -> f64 {
        lock(&self.settings).volume
    }

    fn set_volume(&self, volume: f64) {
        let volume = volume.clamp(0.0, 1.0);
        lock(&self.settings).volume = volume;
        self.mpv.set("volume", &format!("{:.3}", volume * 100.0));
    }

    fn set_muted(&self, muted: bool) {
        self.mpv.set("mute", if muted { "yes" } else { "no" });
    }

    fn has_second_audio(&self) -> bool {
        lock(&self.settings).has_second
    }

    fn set_mix(&self, first: f64, second: f64) {
        let mix = (first.clamp(0.0, 1.0), second.clamp(0.0, 1.0));
        // A jump that is still on its way would undo a command.
        let takes_commands = {
            let status = lock(&self.shared.status);
            status.file_loaded && !status.seeking
        };
        let mut settings = lock(&self.settings);
        let was = std::mem::replace(&mut settings.mix, mix);
        if !settings.has_second || was == mix {
            return;
        }
        if !takes_commands {
            return self.write_filters(&mut settings);
        }
        for (name, from, to) in [("volume@first", was.0, mix.0), ("volume@second", was.1, mix.1)] {
            if from != to {
                // `ld(1)` counts the steps; it begins at 0 with every command.
                let volume = format!("{from:.4}+({:.4})*min(1,st(1,ld(1)+1)/{MIX_STEPS})", to - from);
                let _ = self.mpv.command(&["af-command", "mix", "volume", &volume, name]);
            }
        }
    }

    fn speed(&self) -> f64 {
        self.shared.speed.get()
    }

    fn set_speed(&self, speed: f64) {
        let speed = speed.clamp(0.5, 2.0);
        self.shared.speed.set(speed);
        self.mpv.set_number_later("speed", speed);
    }

    fn audio_device(&self) -> String {
        lock(&self.settings).device.clone()
    }

    /// mpv takes the new device but keeps an open output on the old one, so the output is made again (`ao-reload`).
    fn set_audio_device(&self, id: &str) {
        let device = if id.is_empty() { "auto" } else { id };
        let (changed, wants_sound) = {
            let mut settings = lock(&self.settings);
            let before = std::mem::replace(&mut settings.device, device.into());
            (before != device, settings.wants_sound)
        };
        self.mpv.set("audio-device", device);
        if !changed || !lock(&self.shared.status).file_loaded {
            return;
        }
        self.keep_mix();
        let _ = self.mpv.command(&["ao-reload"]);
        // The old device vanished under mpv: there is no output to reload, and mpv makes none until the audio track is
        // chosen again. Without this the song went on in silence.
        if wants_sound && self.mpv.get("current-ao").is_none() {
            self.mpv.set("aid", "no");
            self.mpv.set("aid", "auto");
            log::info!("{}: no output after the change, audio track chosen again", self.mpv.name);
        }
        log::info!("{}: output is now {device}", self.mpv.name);
    }

    fn set_channel_routing(&self, total: u32, offset: u32) {
        let total = total.max(2);
        self.mpv.set("audio-channels", &if total == 2 { "auto-safe".into() } else { total.to_string() });
        let mut settings = lock(&self.settings);
        settings.routing = (total, offset.min(total - 2));
        self.write_filters(&mut settings);
    }

    fn level_rms(&self) -> f64 {
        self.shared.level.get()
    }

    fn list_audio_devices(&self) -> Vec<OutputDevice> {
        outputs::from_mpv(&self.mpv.get("audio-device-list").unwrap_or_default())
    }
}

impl Drop for MpvPlayer {
    /// The order is strict: drawing thread, render context, `quit`, event thread, instance.
    fn drop(&mut self) {
        lock(&self.loading).cancel();
        self.shared.stop.store(true, Ordering::SeqCst);
        self.shared.draw.set();
        if let Some(thread) = self.render_thread.take() {
            let _ = thread.join();
        }
        if !self.picture.is_null() {
            // SAFETY: nobody draws any more, and after the first call mpv does not use `shared`.
            unsafe {
                (api().mpv_render_context_set_update_callback)(self.picture, None, null_mut());
                (api().mpv_render_context_free)(self.picture);
            }
        }
        if let Some(thread) = self.event_thread.take() {
            let _ = self.mpv.command(&["quit"]);
            let _ = thread.join();
        }
        // SAFETY: the last use of the instance.
        unsafe { (api().mpv_terminate_destroy)(self.mpv.handle) };
        log::debug!("{}: closed", self.mpv.name);
    }
}

// ── mpv's events ────────────────────────────────────────────────────────────

fn event_loop(mpv: Mpv, shared: Arc<Shared>) {
    let mut metered = Instant::now();
    loop {
        // SAFETY: only this thread waits for events; the event is valid until the next call.
        let event = unsafe { &*(api().mpv_wait_event)(mpv.handle, 0.05) };
        if metered.elapsed() >= METER_PERIOD {
            metered = Instant::now();
            let playing = lock(&shared.status).state == MediaState::Playing;
            let level = if playing { mpv.get("af-metadata/meter").and_then(|json| rms(&json)) } else { Some(0.0) };
            if let Some(level) = level {
                shared.level.set(level);
            }
        }
        if event.id == names::event::SHUTDOWN {
            return;
        }
        // SAFETY: the event is what its number says.
        unsafe { shared.handle(event, &mpv) };
    }
}

/// The channels' `astats` values as one RMS, 0–1.
fn rms(json: &str) -> Option<f64> {
    let values: serde_json::Map<String, serde_json::Value> = serde_json::from_str(json).ok()?;
    let squares: Vec<f64> = values
        .iter()
        .filter(|(name, _)| name.ends_with(".RMS_level"))
        .filter_map(|(_, value)| value.as_str()?.parse::<f64>().ok())
        .map(|db| if db < -90.0 || db.is_nan() { 0.0 } else { 10f64.powf(db / 10.0) })
        .collect();
    (!squares.is_empty()).then(|| (squares.iter().sum::<f64>() / squares.len() as f64).sqrt())
}

impl Shared {
    /// # Safety
    /// `event` comes from mpv and is still valid.
    unsafe fn handle(&self, event: &Event, mpv: &Mpv) {
        match event.id {
            names::event::LOG_MESSAGE => {
                // SAFETY: the data of this event.
                let line = unsafe {
                    let message = &*event.data.cast::<EventLog>();
                    format!("mpv[{}] {}", string(message.prefix), string(message.text).trim_end())
                };
                log::warn!("{}: {line}", self.name);
                let log = &mut lock(&self.status).log;
                log.push_back(line);
                if log.len() > LOG_LINES {
                    log.pop_front();
                }
            }
            names::event::SET_PROPERTY_REPLY if event.error < 0 => {
                log::warn!("{}: a setting was refused: {}", self.name, error_text(event.error));
            }
            names::event::START_FILE => lock(&self.status).file_started = true,
            names::event::FILE_LOADED => {
                let mut status = lock(&self.status);
                if status.file_started {
                    status.file_loaded = true;
                    self.recompute(&mut status);
                }
            }
            names::event::PLAYBACK_RESTART => self.update(|s| s.seeking = false),
            names::event::END_FILE => {
                // SAFETY: the data of this event.
                let end = unsafe { &*event.data.cast::<EventEnd>() };
                self.file_ended(end.reason, end.error);
            }
            // SAFETY: the data of this event.
            names::event::PROPERTY_CHANGE => unsafe { self.property_changed(&*event.data.cast::<EventProperty>(), mpv) },
            _ => {}
        }
    }

    /// # Safety
    /// `property` comes from mpv and is still valid.
    unsafe fn property_changed(&self, property: &EventProperty, mpv: &Mpv) {
        // SAFETY: the data has the format that comes with it.
        let (name, number, flag, whole) = unsafe {
            let is = |format| property.format == format && !property.data.is_null();
            (
                CStr::from_ptr(property.name).to_bytes(),
                is(names::format::DOUBLE).then(|| *property.data.cast::<f64>()),
                is(names::format::FLAG).then(|| *property.data.cast::<c_int>() != 0),
                is(names::format::INT64).then(|| *property.data.cast::<i64>()),
            )
        };
        match (name, number, flag, whole) {
            (b"time-pos", Some(at), ..) => self.reported(at, mpv),
            (b"dwidth", .., Some(width)) => self.width.store(width, Ordering::Relaxed),
            (b"dheight", .., Some(height)) => self.height.store(height, Ordering::Relaxed),
            (b"duration", number, ..) => lock(&self.status).duration_sec = number,
            (b"demuxer-cache-duration", number, ..) => self.update(|s| s.cache_sec = number.unwrap_or(0.0)),
            (b"pause", _, Some(paused), _) => {
                if paused {
                    self.stands_still(mpv);
                }
                self.update(|s| s.paused = paused);
            }
            (b"paused-for-cache", _, Some(waits), _) => self.update(|s| s.waits_for_cache = waits),
            _ => {}
        }
    }

    /// mpv says its time.
    fn reported(&self, time_pos_sec: f64, mpv: &Mpv) {
        let (seeking, paused, played) = {
            let status = lock(&self.status);
            (status.seeking, status.paused, status.played)
        };
        if seeking {
            return;
        }
        let sec = match &mut *lock(&self.by_the_sound) {
            // In pause it is where the pause or a jump has put it. mpv's times are no help there: the picture's is ahead by
            // another distance than before, and the sound's still counts what it has thrown away, until it plays again.
            Some(_) if paused && played => return,
            Some(position) => position.at(time_pos_sec, if paused { None } else { mpv.sound_sec() }),
            None => time_pos_sec,
        };
        self.still_at(sec);
    }

    /// The pause begins. The last report is up to one picture old, and the clock stands where it was.
    fn stands_still(&self, mpv: &Mpv) {
        let is_playing = {
            let status = lock(&self.status);
            !status.paused && !status.seeking
        };
        if is_playing
            && lock(&self.by_the_sound).is_some()
            && let Some(sec) = mpv.sound_sec()
        {
            self.still_at(sec);
        }
    }

    /// Unless a jump was asked for while mpv answered: then this is the old place.
    fn still_at(&self, sec: f64) {
        let status = lock(&self.status);
        if !status.seeking {
            self.set_position(sec);
        }
    }

    fn set_position(&self, sec: f64) {
        *lock(&self.position) = Position { sec, at: Instant::now() };
    }

    fn update(&self, change: impl FnOnce(&mut Status)) {
        let mut status = lock(&self.status);
        change(&mut status);
        self.recompute(&mut status);
    }

    fn file_ended(&self, reason: c_int, code: c_int) {
        let mut status = lock(&self.status);
        if !status.file_started {
            return;
        }
        status.file_started = false;
        status.file_loaded = false;
        status.seeking = false;
        // Closed: mpv calls it an error that its picture has nowhere to go any more.
        if self.stop.load(Ordering::SeqCst) {
            return;
        }
        // A stream that broke off looks like the end of the file to mpv.
        let broken = lock(&self.streams).as_ref().and_then(SongStreams::failure);
        let error = broken.or((reason == names::end_reason::ERROR).then(|| error_text(code))).map(|what| {
            // The first line says what happened, mpv's own lines follow for the details and the explanation.
            let lines: Vec<String> = [what].into_iter().chain(status.log.iter().cloned()).collect();
            lines.join("\n")
        });
        if status.loading {
            let why = error.unwrap_or_else(|| "the file ended while it was loading".into());
            status.outcome = Some(Err(MediaError::new(why)));
            self.changed.notify_all();
        } else if let Some(error) = error {
            log::error!("{}: playback failed: {error}", self.name);
            self.set_state(&mut status, MediaState::Error);
            (self.events)(PlayerEvent::Error(error));
        } else if reason == names::end_reason::EOF {
            self.set_state(&mut status, MediaState::Ended);
            (self.events)(PlayerEvent::Ended);
        } else {
            self.set_state(&mut status, MediaState::Idle);
        }
    }

    fn recompute(&self, status: &mut Status) {
        if !status.file_loaded {
            return;
        }
        if status.loading {
            let left = status.duration_sec.map_or(f64::MAX, |duration| duration - lock(&self.position).sec);
            // mpv reads ahead only on the network; a local file is ready as soon as it is loaded.
            if !status.network || status.cache_sec >= READY_CACHE_SEC || status.cache_sec >= left - 0.1 {
                status.outcome.get_or_insert(Ok(()));
                self.changed.notify_all();
            }
            return self.set_state(status, MediaState::Buffering);
        }
        let state = match (status.paused, status.waits_for_cache || status.seeking) {
            (true, _) if status.played => MediaState::Paused,
            (true, _) => MediaState::Ready,
            (false, true) => MediaState::Buffering,
            (false, false) => MediaState::Playing,
        };
        self.set_state(status, state);
    }

    /// Told with the lock held, so the events arrive in order.
    fn set_state(&self, status: &mut Status, state: MediaState) {
        if status.state != state {
            status.state = state;
            if state == MediaState::Playing {
                // The last report is from before the pause: it ages from here.
                lock(&self.position).at = Instant::now();
            }
            log::debug!("{}: {state:?}", self.name);
            (self.events)(PlayerEvent::State(state));
        }
    }
}

// ── Drawing ─────────────────────────────────────────────────────────────────

struct Context(Handle);

// SAFETY: used by the drawing thread only.
unsafe impl Send for Context {}

unsafe extern "C" fn on_update(shared: *mut c_void) {
    // SAFETY: the pointer given with the callback; it lives until the callback is removed.
    unsafe { &*shared.cast::<Shared>() }.draw.set();
}

fn render_loop(context: Context, shared: Arc<Shared>, source: FrameSource) {
    let context = context.0;
    let stopped = || shared.stop.load(Ordering::SeqCst);
    while !stopped() {
        shared.draw.wait(Duration::from_millis(250));
        // SAFETY: the context lives until this thread has ended.
        if stopped() || unsafe { (api().mpv_render_context_update)(context) } & names::render::UPDATE_FRAME == 0 {
            continue;
        }
        let size = (shared.width.load(Ordering::Relaxed), shared.height.load(Ordering::Relaxed));
        let (width, height) = target_size(Some((size.0.max(0) as usize, size.1.max(0) as usize)));
        let mut frame = loop {
            match source.acquire(width, height) {
                Some(frame) => break frame,
                // Every slot is on its way to a screen.
                None if !stopped() => std::thread::sleep(Duration::from_millis(1)),
                None => return,
            }
        };
        let mut size = [width as c_int, height as c_int];
        let mut stride = frame.stride;
        let mut parameters = [
            RenderParam { kind: names::render::SW_SIZE, data: size.as_mut_ptr().cast() },
            RenderParam { kind: names::render::SW_FORMAT, data: c"bgr0".as_ptr().cast_mut().cast() },
            RenderParam { kind: names::render::SW_STRIDE, data: (&raw mut stride).cast() },
            RenderParam { kind: names::render::SW_POINTER, data: frame.bytes_mut().as_mut_ptr().cast() },
            RenderParam { kind: names::render::END, data: null_mut() },
        ];
        // SAFETY: the frame has `stride` × height bytes. mpv waits for the frame's time in here by itself.
        let code = unsafe { (api().mpv_render_context_render)(context, parameters.as_mut_ptr()) };
        if code < 0 {
            log::warn!("{}: a frame was not drawn: {}", shared.name, error_text(code));
        } else {
            source.publish(frame);
        }
    }
}
