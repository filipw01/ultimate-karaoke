use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use uk_media::{
    AHEAD_LOOP_SEC, Cancel, ChannelKind, FrameSource, LoadOptions, MediaChannel, MediaError, MediaPlan, MediaPlayer, MediaSource,
    MediaState, OutputDevice, PictureState, PlayerEvent, PlayerEvents, PlayerFactory, SongMedia, resolve,
};

use crate::wait_until;

/// Remembers what it was told. A file whose name has "broken" in it fails, "slow" never gets ready, "late" is ready after
/// three seconds. With a picture it shows its first frame when it is ready.
struct FakePlayer {
    name: String,
    events: PlayerEvents,
    state: Mutex<State>,
    picture: Option<FrameSource>,
}

#[derive(Clone)]
struct State {
    state: MediaState,
    volume: f64,
    has_second: bool,
    mix: (f64, f64),
    muted: bool,
    speed: f64,
    device: String,
    routing: (u32, u32),
    position: f64,
    seeks: Vec<f64>,
}

impl FakePlayer {
    fn get(&self) -> State {
        self.state.lock().unwrap().clone()
    }

    fn set(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.state.lock().unwrap());
    }

    fn enter(&self, state: MediaState) {
        self.set(|s| s.state = state);
        (self.events)(PlayerEvent::State(state));
    }
}

impl MediaPlayer for FakePlayer {
    fn name(&self) -> &str {
        &self.name
    }

    fn load(&self, source: &MediaSource, options: &LoadOptions, cancel: &Cancel) -> Result<(), MediaError> {
        self.enter(MediaState::Loading);
        let second = options.second_audio.as_ref().map(|path| MediaSource::file(path).to_string());
        self.set(|s| {
            s.position = options.start_sec;
            s.has_second = second.is_some_and(|name| !name.contains("broken"));
        });
        let name = source.to_string();
        if name.contains("broken") {
            self.enter(MediaState::Error);
            return Err(MediaError::Failed(format!("{name} is broken")));
        }
        let began = Instant::now();
        while name.contains("slow") || (name.contains("late") && began.elapsed() < Duration::from_secs(3)) {
            if cancel.is_cancelled() {
                return Err(MediaError::Cancelled);
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        if let Some(picture) = &self.picture {
            picture.publish(picture.acquire(4, 4).expect("a free slot"));
        }
        self.enter(MediaState::Ready);
        Ok(())
    }

    fn play(&self) {
        self.enter(MediaState::Playing);
    }
    fn pause(&self) {
        self.enter(MediaState::Paused);
    }
    fn unload(&self) {}
    fn seek(&self, position_sec: f64) {
        self.set(|s| {
            s.position = position_sec;
            s.seeks.push(position_sec);
        });
    }
    fn position_sec(&self) -> f64 {
        self.get().position
    }
    fn duration_sec(&self) -> Option<f64> {
        Some(180.0)
    }
    fn state(&self) -> MediaState {
        self.get().state
    }
    fn volume(&self) -> f64 {
        self.get().volume
    }
    fn set_volume(&self, volume: f64) {
        self.set(|s| s.volume = volume);
    }
    fn set_muted(&self, muted: bool) {
        self.set(|s| s.muted = muted);
    }
    fn has_second_audio(&self) -> bool {
        self.get().has_second
    }
    fn set_mix(&self, first: f64, second: f64) {
        self.set(|s| s.mix = (first, second));
    }
    fn speed(&self) -> f64 {
        self.get().speed
    }
    fn set_speed(&self, speed: f64) {
        self.set(|s| s.speed = speed);
    }
    fn audio_device(&self) -> String {
        self.get().device
    }
    fn set_audio_device(&self, id: &str) {
        self.set(|s| s.device = id.into());
    }
    fn set_channel_routing(&self, total: u32, offset: u32) {
        self.set(|s| s.routing = (total, offset));
    }
    fn level_rms(&self) -> f64 {
        0.0
    }
    fn list_audio_devices(&self) -> Vec<OutputDevice> {
        vec![OutputDevice::system_default()]
    }
}

#[derive(Default)]
struct FakeFactory(Mutex<Vec<Arc<FakePlayer>>>);

impl FakeFactory {
    fn players(&self) -> Vec<Arc<FakePlayer>> {
        self.0.lock().unwrap().clone()
    }

    fn player(&self, name: &str) -> Arc<FakePlayer> {
        self.players().into_iter().rev().find(|p| p.name == name).unwrap_or_else(|| panic!("no player {name}"))
    }
}

impl PlayerFactory for FakeFactory {
    fn create(&self, name: &str, picture: Option<FrameSource>, events: PlayerEvents) -> Result<Arc<dyn MediaPlayer>, MediaError> {
        let state = State {
            state: MediaState::Idle,
            volume: 0.0,
            has_second: false,
            mix: (0.0, 0.0),
            muted: false,
            speed: 1.0,
            device: "auto".into(),
            routing: (2, 0),
            position: 0.0,
            seeks: vec![],
        };
        let player = Arc::new(FakePlayer { name: name.into(), events, state: Mutex::new(state), picture });
        self.0.lock().unwrap().push(player.clone());
        Ok(player)
    }
}

type Heard = Arc<Mutex<Vec<PlayerEvent>>>;

fn game() -> (Arc<FakeFactory>, Arc<MediaChannel>, Heard) {
    let factory = Arc::new(FakeFactory::default());
    let heard = Heard::default();
    let hear = heard.clone();
    let channel = MediaChannel::new(ChannelKind::Game, factory.clone(), move |e| hear.lock().unwrap().push(e));
    (factory, Arc::new(channel), heard)
}

fn plan(song: SongMedia) -> MediaPlan {
    resolve(&song, 720).unwrap()
}

fn mp3(path: &str) -> SongMedia {
    SongMedia { audio_path: Some(Path::new(path).into()), ..Default::default() }
}

fn with_video(path: &str) -> SongMedia {
    SongMedia { video_path: Some(path.into()), video_gap_sec: 3.0, ..mp3("/songs/a.mp3") }
}

fn with_stems() -> SongMedia {
    SongMedia {
        instrumental_path: Some("/songs/instrumental.ogg".into()),
        vocals_gain: 0.5,
        instrumental_gain: 1.0,
        ..mp3("/songs/vocals.ogg")
    }
}

/// Regression: with a song loaded, switching the game output to the headphones only applied to the next load; play still
/// sounded on the old device.
#[test]
fn output_change_reaches_the_loaded_song() {
    let (factory, channel, _) = game();
    channel.set_routing("coreaudio/speakers", 2, 0);
    channel.load(plan(mp3("/songs/a.mp3")), &Cancel::default()).unwrap();

    channel.set_routing("coreaudio/headphones", 2, 0);

    assert_eq!(factory.players()[0].audio_device(), "coreaudio/headphones");
}

#[test]
fn routing_and_volume_reach_the_next_song() {
    let (factory, channel, _) = game();
    channel.set_routing("pipewire/motu", 6, 9); // no such pair: the last one
    channel.set_gain(0.4);
    channel.load(plan(with_stems()), &Cancel::default()).unwrap();

    let player = factory.player("game-audio").get();
    assert_eq!((player.device.as_str(), player.routing), ("pipewire/motu", (6, 4)));
    assert_eq!((player.volume, player.mix), (0.4, (0.5, 1.0)));
}

#[test]
fn stems_play_as_the_song_was_recorded_unless_told_otherwise() {
    let (factory, channel, _) = game();
    assert_eq!(channel.track_gains(), (1.0, 1.0));
    let song = SongMedia { instrumental_path: Some("/songs/instrumental.ogg".into()), ..mp3("/songs/vocals.ogg") };
    channel.load(plan(song), &Cancel::default()).unwrap();

    assert_eq!(factory.players().len(), 1, "one player for both: two are never in step");
    let player = factory.player("game-audio").get();
    assert_eq!((player.volume, player.mix), (1.0, (1.0, 1.0)));
}

#[test]
fn a_missing_picture_does_not_stop_the_song() {
    let (_, channel, heard) = game();
    channel.load(plan(with_video("/songs/broken.mp4")), &Cancel::default()).unwrap();

    assert_eq!(channel.state(), MediaState::Ready);
    assert!(!channel.frames().has_source());
    wait_until("ready is told", || heard.lock().unwrap().contains(&PlayerEvent::State(MediaState::Ready)));
    assert!(!heard.lock().unwrap().contains(&PlayerEvent::State(MediaState::Error)));
}

#[test]
fn without_the_instrumental_the_vocals_play_at_full_volume() {
    let (factory, channel, _) = game();
    let song = SongMedia { instrumental_path: Some("/songs/broken.ogg".into()), ..with_stems() };
    channel.load(plan(song), &Cancel::default()).unwrap();

    assert!(!channel.has_separate_tracks());
    assert_eq!(factory.player("game-audio").volume(), 1.0);
}

#[test]
fn a_broken_song_fails_and_does_not_wait_for_its_picture() {
    let (_, channel, _) = game();
    let song = SongMedia { video_path: Some("/songs/slow.mp4".into()), ..mp3("/songs/broken.mp3") };
    let start = Instant::now();

    assert_eq!(channel.load(plan(song), &Cancel::default()), Err(MediaError::Failed("broken.mp3 is broken".into())));
    assert!(start.elapsed() < Duration::from_secs(2));
    assert_eq!(channel.state(), MediaState::Error);
}

#[test]
fn the_picture_is_silent_and_follows_the_sound() {
    let (factory, channel, _) = game();
    channel.load(plan(with_video("/songs/video.mp4")), &Cancel::default()).unwrap();
    let picture = factory.player("game-picture");
    assert!(picture.get().muted && channel.frames().has_source());

    channel.play();
    wait_until("the picture plays", || picture.state() == MediaState::Playing);
    channel.pause();
    wait_until("the picture stops", || picture.state() == MediaState::Paused);
    channel.seek(60.0);
    assert_eq!((channel.position_sec(), picture.position_sec()), (60.0, 63.0));
}

#[test]
fn another_song_ends_a_running_load() {
    let (_, channel, _) = game();
    let slow = std::thread::spawn({
        let channel = channel.clone();
        move || channel.load(plan(mp3("/songs/slow.mp3")), &Cancel::default())
    });
    wait_until("the first load runs", || channel.state() == MediaState::Loading);

    channel.load(plan(mp3("/songs/a.mp3")), &Cancel::default()).unwrap();

    assert_eq!(slow.join().unwrap(), Err(MediaError::Cancelled));
    assert_eq!(channel.state(), MediaState::Ready);
    assert_eq!(channel.plan().unwrap().audio.source, MediaSource::file("/songs/a.mp3"));
}

#[test]
fn closing_ends_a_running_load() {
    let (_, channel, _) = game();
    let slow = std::thread::spawn({
        let channel = channel.clone();
        move || channel.load(plan(mp3("/songs/slow.mp3")), &Cancel::default())
    });
    wait_until("the load runs", || channel.state() == MediaState::Loading);

    channel.unload();

    assert_eq!(slow.join().unwrap(), Err(MediaError::Cancelled));
    assert_eq!((channel.state(), channel.plan()), (MediaState::Idle, None));
}

#[test]
fn an_old_songs_events_are_not_told() {
    let (factory, channel, heard) = game();
    channel.load(plan(mp3("/songs/a.mp3")), &Cancel::default()).unwrap();
    let old = factory.player("game-audio");
    channel.load(plan(mp3("/songs/b.mp3")), &Cancel::default()).unwrap();

    (old.events)(PlayerEvent::Ended);
    (factory.player("game-audio").events)(PlayerEvent::Error("the new one".into()));

    wait_until("the new song is heard", || heard.lock().unwrap().contains(&PlayerEvent::Error("the new one".into())));
    assert!(!heard.lock().unwrap().contains(&PlayerEvent::Ended));
}

#[test]
fn a_clock_kept_after_its_song_stands_still() {
    let (factory, channel, _) = game();
    channel.load(plan(mp3("/songs/a.mp3")), &Cancel::default()).unwrap();
    channel.seek(12.0);
    let clock = channel.clock().unwrap();
    assert_eq!(clock.position_sec(), 12.0);

    factory.0.lock().unwrap().clear();
    channel.unload();

    assert!(!clock.is_running());
    assert_eq!(clock.position_sec(), 12.0);
}

#[test]
fn the_device_list_keeps_one_player_and_never_asks_the_songs() {
    let (factory, channel, _) = game();
    channel.load(plan(mp3("/songs/a.mp3")), &Cancel::default()).unwrap();
    for _ in 0..3 {
        assert_eq!(channel.list_audio_devices(), [OutputDevice::system_default()]);
    }
    let names: Vec<_> = factory.players().iter().map(|p| p.name.clone()).collect();
    assert_eq!(names, ["game-audio", "game-probe"]);
}

fn pictures_told(channel: &MediaChannel) -> Arc<Mutex<Vec<PictureState>>> {
    let told: Arc<Mutex<Vec<PictureState>>> = Arc::default();
    let tell = told.clone();
    channel.on_picture(move |state| tell.lock().unwrap().push(state));
    told
}

#[test]
fn the_first_frame_is_told_before_the_song_starts() {
    let (factory, channel, _) = game();
    let told = pictures_told(&channel);
    channel.load(plan(with_video("/songs/video.mp4")), &Cancel::default()).unwrap();

    wait_until("shown is told", || *told.lock().unwrap() == [PictureState::Shown]);
    assert_eq!(channel.picture(), PictureState::Shown);
    assert_eq!(factory.player("game-audio").state(), MediaState::Ready, "nothing played for it");
}

#[test]
fn a_song_without_a_picture_says_so_at_once() {
    for song in [mp3("/songs/a.mp3"), with_video("/songs/broken.mp4")] {
        let (_, channel, _) = game();
        let told = pictures_told(&channel);
        let began = Instant::now();
        channel.load(plan(song), &Cancel::default()).unwrap();
        assert!(began.elapsed() < Duration::from_millis(500), "it waited {:?} for nothing", began.elapsed());

        assert_eq!(channel.picture(), PictureState::None);
        wait_until("none is told", || *told.lock().unwrap() == [PictureState::None]);
    }
}

#[test]
fn a_late_picture_does_not_hold_the_song_and_joins_it_when_it_comes() {
    let (factory, channel, _) = game();
    let told = pictures_told(&channel);
    let began = Instant::now();
    channel.load(plan(with_video("/songs/late.mp4")), &Cancel::default()).unwrap();

    assert!(began.elapsed() < Duration::from_millis(2500), "the song waited {:?} for its picture", began.elapsed());
    assert_eq!(channel.picture(), PictureState::Waiting);
    channel.play();
    let picture = factory.player("game-picture");
    wait_until("the picture comes and plays with the song", || picture.state() == MediaState::Playing);
    wait_until("shown is told", || *told.lock().unwrap() == [PictureState::Shown]);
}

#[test]
fn another_song_ends_a_late_picture_and_hears_nothing_of_it() {
    let (factory, channel, heard) = game();
    let told = pictures_told(&channel);
    channel.load(plan(with_video("/songs/late.mp4")), &Cancel::default()).unwrap();
    let late = factory.player("game-picture");
    channel.load(plan(mp3("/songs/b.mp3")), &Cancel::default()).unwrap();

    // Held by the factory and here only: the channel let it go when its load ended.
    wait_until("the late picture's load ends", || Arc::strong_count(&late) == 2);
    wait_until("none is told", || *told.lock().unwrap() == [PictureState::None]);
    // The late load's thread has one step left when it lets its player go. What it told would come before this event: the
    // channel tells everything on one thread, in order.
    std::thread::sleep(Duration::from_millis(50));
    let last = PlayerEvent::Error("the last one".into());
    (factory.player("game-audio").events)(last.clone());
    wait_until("the last event is told", || heard.lock().unwrap().contains(&last));
    assert_eq!(*told.lock().unwrap(), [PictureState::None], "nothing of the late picture");
    assert!(!channel.frames().has_source());
}

#[test]
fn the_picture_runs_ahead_silently_and_the_song_starts_from_its_beginning() {
    let (factory, channel, _) = game();
    channel.load(plan(with_video("/songs/video.mp4")), &Cancel::default()).unwrap();
    let (audio, picture) = (factory.player("game-audio"), factory.player("game-picture"));

    channel.set_picture_ahead(true);
    assert_eq!(picture.state(), MediaState::Playing);
    assert!(picture.get().muted);
    picture.set(|s| s.position = 20.0);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!((audio.state(), channel.clock().unwrap().is_running()), (MediaState::Ready, false));

    channel.play();

    assert_eq!(picture.get().seeks, [3.0], "back to where the song begins");
    assert_eq!(audio.state(), MediaState::Playing);
    assert!(audio.get().seeks.is_empty(), "the sound is not touched");
    wait_until("the picture follows the song again", || picture.state() == MediaState::Playing);
}

#[test]
fn ahead_the_picture_begins_again_after_a_minute() {
    let (factory, channel, _) = game();
    channel.load(plan(with_video("/songs/video.mp4")), &Cancel::default()).unwrap();
    let picture = factory.player("game-picture");
    channel.set_picture_ahead(true);

    picture.set(|s| s.position = 3.0 + AHEAD_LOOP_SEC + 0.5);

    wait_until("from the beginning again", || picture.position_sec() == 3.0);
    channel.set_picture_ahead(false);
    assert_eq!(picture.state(), MediaState::Paused);
}

#[test]
fn a_picture_that_comes_with_the_sound_does_not_run_ahead() {
    let (factory, channel, _) = game();
    let song = SongMedia { video_path: Some("/songs/video.mp4".into()), ..Default::default() };
    channel.load(plan(song), &Cancel::default()).unwrap();

    channel.set_picture_ahead(true);

    let audio = factory.player("game-audio");
    assert_eq!((audio.state(), factory.players().len()), (MediaState::Ready, 1));
    assert_eq!(channel.picture(), PictureState::Shown, "its first frame stands");
}
