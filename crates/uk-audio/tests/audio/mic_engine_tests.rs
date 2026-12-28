//! The microphones' engine: a wireless receiver drops out and comes back, and the rest.

use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use uk_audio::mics::{MicEngine, MicEvent, MicSlot, PitchSample};
use uk_audio::{BlockTime, InputAccess, LineStats};
use uk_core::players::MicBinding;
use uk_core::players::MicChannelSide::{Left, Right};

use crate::support::{FakeBackend, device, interleave, tone};

const WAIT: Duration = Duration::from_secs(2);
const LOOK: Duration = Duration::from_millis(10);

fn dongles() -> Vec<uk_audio::AudioDevice> {
    vec![device("dongle 1", 2, 0, 48000.0), device("dongle 2", 2, 0, 48000.0), device("speaker", 0, 2, 48000.0)]
}

fn slot(player_id: i32, device: &str, channel: uk_core::players::MicChannelSide) -> MicSlot {
    MicSlot { player_id, mic: MicBinding::new(device, channel), input_gain: 1.0, threshold: 0.003 }
}

fn start(backend: &Arc<FakeBackend>, slots: &[MicSlot]) -> (MicEngine, Receiver<MicEvent>) {
    let (send, events) = channel();
    let engine = MicEngine::start_with(backend.clone(), slots, LOOK, move |event| {
        let _ = send.send(event);
    });
    (engine, events)
}

#[test]
fn two_players_share_one_stream_of_their_dongle() {
    let backend = Arc::new(FakeBackend::new(dongles()));
    let (engine, events) = start(&backend, &[slot(1, "dongle 1", Left), slot(3, "dongle 2", Left), slot(2, "dongle 1", Right)]);

    assert_eq!(2, backend.open_lines.load(SeqCst));
    assert!(engine.is_running());
    assert_eq!(vec![1, 2, 3], {
        let mut players: Vec<i32> = engine.inputs().iter().map(|i| i.player_id()).collect();
        players.sort_unstable();
        players
    });

    let block = interleave(&tone(220.0, 48000.0, 4800, 0.3), &tone(440.0, 48000.0, 4800, 0.3));
    backend.push("dongle 1", &block, 2, &BlockTime::default());
    let heard = |player: i32| {
        (0..20).find_map(|_| match events.recv_timeout(WAIT).unwrap() {
            MicEvent::Analyzed(samples) => {
                samples.iter().find(|s| s.player_id == player && s.midi_note > 0.0).map(|s| s.midi_note)
            }
            _ => None,
        })
    };
    assert_eq!(Some(57.0), heard(1));
    assert_eq!(Some(69.0), heard(2));

    drop(engine);
    assert_eq!(0, backend.open_lines.load(SeqCst), "stopping closes the streams");
}

#[test]
fn a_mic_that_does_not_answer_is_named_and_the_others_run() {
    let mut backend = FakeBackend::new(dongles());
    backend.hanging.push("dongle 1".into());
    let backend = Arc::new(backend);
    let (engine, _events) = start(&backend, &[slot(1, "dongle 1", Left), slot(2, "dongle 1", Right), slot(3, "dongle 2", Left)]);

    assert_eq!([1, 2], engine.not_responding());
    assert!(engine.input(1).is_none());
    assert!(engine.input(3).is_some());
}

#[test]
fn missing_refused_and_output_only_devices_are_left_out() {
    let mut backend = FakeBackend::new(dongles());
    backend.refusing.push("dongle 2".into());
    let backend = Arc::new(backend);
    let (engine, _events) = start(&backend, &[slot(1, "gone", Left), slot(2, "speaker", Left), slot(3, "dongle 2", Left)]);

    assert!(!engine.is_running());
    assert!(engine.not_responding().is_empty());
    assert!(engine.inputs().is_empty());
}

#[test]
fn an_unplugged_device_is_reported_once() {
    let backend = Arc::new(FakeBackend::new(dongles()));
    let (_engine, events) = start(&backend, &[slot(1, "dongle 1", Left), slot(2, "dongle 1", Right)]);
    backend.active.store(false, SeqCst);

    let lost: Vec<String> = (0..10)
        .filter_map(|_| match events.recv_timeout(WAIT).unwrap() {
            MicEvent::DeviceLost(device) => Some(device),
            _ => None,
        })
        .collect();

    assert_eq!(["dongle 1"], lost[..]);
}

/// The app reacts to a lost mic by stopping everything, from inside the event.
#[test]
fn the_engine_can_be_stopped_from_its_own_event() {
    use std::sync::Mutex;
    let backend = Arc::new(FakeBackend::new(dongles()));
    let kept: Arc<Mutex<Option<MicEngine>>> = Arc::default();
    let (inside, (done, stopped)) = (kept.clone(), channel());
    let engine = MicEngine::start(backend.clone(), &[slot(1, "dongle 1", Left)], move |_| {
        if let Some(engine) = inside.lock().unwrap().take() {
            drop(engine);
            let _ = done.send(());
        }
    });
    *kept.lock().unwrap() = Some(engine);

    stopped.recv_timeout(WAIT).expect("no deadlock");
    assert_eq!(0, backend.open_lines.load(SeqCst));
}

/// The next sample of a player for which `is_so`, and what happened to the devices before it.
fn next(events: &Receiver<MicEvent>, player: i32, is_so: impl Fn(&PitchSample) -> bool) -> Vec<MicEvent> {
    let mut before = vec![];
    for _ in 0..60 {
        match events.recv_timeout(WAIT).unwrap() {
            MicEvent::Analyzed(samples) if samples.iter().any(|s| s.player_id == player && is_so(s)) => return before,
            MicEvent::Analyzed(_) => {}
            event => before.push(event),
        }
    }
    panic!("never; but {before:?}");
}

fn sing(backend: &FakeBackend, device: &str) {
    let voice = tone(440.0, 48000.0, 4800, 0.3);
    backend.push(device, &interleave(&voice, &voice), 2, &BlockTime::default());
}

#[test]
fn a_device_that_drops_out_is_silent_and_comes_back_into_the_same_chain() {
    let backend = Arc::new(FakeBackend::new(dongles()));
    backend.plugged_in(&["dongle 1", "dongle 2"]);
    let (engine, events) = start(&backend, &[slot(1, "dongle 1", Left), slot(2, "dongle 2", Left)]);
    sing(&backend, "dongle 1");
    sing(&backend, "dongle 2");
    next(&events, 1, |s| s.midi_note == 69.0);
    next(&events, 2, |s| s.midi_note == 69.0);

    backend.plugged_in(&["dongle 2"]);
    let gone = MicEvent::DeviceLost("dongle 1".into());
    assert_eq!([gone], next(&events, 1, |s| s.midi_note < 0.0 && s.level_rms == 0.0)[..], "no note goes on for ever");
    let input = engine.input(1).unwrap();
    assert_eq!((0.0, true), (input.level_rms(), input.is_gated()));
    assert_eq!(["dongle 1"], engine.waiting()[..]);
    assert!(next(&events, 2, |s| s.midi_note == 69.0).is_empty(), "the other one sings on, and it is said once");
    assert_eq!(1, backend.open_lines.load(SeqCst), "the stream of the one that is gone is closed");

    input.set_input_gain(0.5);
    backend.plugged_in(&["dongle 1", "dongle 2"]);
    assert_eq!(Some(MicEvent::DeviceBack("dongle 1".into())), wait_back(&events));
    assert!(engine.waiting().is_empty());
    sing(&backend, "dongle 1");
    next(&events, 1, |s| s.midi_note == 69.0);
    assert!((input.level_rms() - 0.15 / 2f64.sqrt()).abs() < 0.01, "with the gain it had: {}", input.level_rms());
    drop(engine);
    assert_eq!(0, backend.open_lines.load(SeqCst));
}

#[test]
fn a_device_away_at_the_start_is_waited_for() {
    let backend = Arc::new(FakeBackend::new(dongles()));
    backend.plugged_in(&["dongle 2"]);
    let (engine, events) = start(&backend, &[slot(1, "dongle 1", Left), slot(2, "dongle 2", Left)]);
    assert_eq!(["dongle 1"], engine.waiting()[..]);
    assert!(engine.is_running() && engine.input(1).is_some());
    assert!(next(&events, 1, |s| s.midi_note < 0.0).is_empty(), "nothing was lost");

    backend.plugged_in(&["dongle 1", "dongle 2"]);
    assert_eq!(Some(MicEvent::DeviceBack("dongle 1".into())), wait_back(&events));
    assert_eq!(2, backend.open_lines.load(SeqCst));
}

#[test]
fn a_microphone_in_use_is_waited_for() {
    let backend = Arc::new(FakeBackend::new(dongles()));
    backend.plugged_in(&["dongle 1", "dongle 2"]);
    backend.access.lock().unwrap().insert("dongle 1".into(), InputAccess::InUse { by: Some("zoom".into()) });
    let (engine, events) = start(&backend, &[slot(1, "dongle 1", Left), slot(2, "dongle 2", Left)]);
    assert_eq!(["dongle 1"], engine.waiting()[..]);
    sing(&backend, "dongle 2");
    assert!(next(&events, 2, |s| s.midi_note == 69.0).is_empty(), "the others are heard");

    backend.access.lock().unwrap().clear();
    assert_eq!(Some(MicEvent::DeviceBack("dongle 1".into())), wait_back(&events));
    sing(&backend, "dongle 1");
    next(&events, 1, |s| s.midi_note == 69.0);
}

#[test]
fn one_the_sound_server_gave_up_is_opened_again() {
    let backend = Arc::new(FakeBackend::new(dongles()));
    backend.plugged_in(&["dongle 1"]);
    backend.access.lock().unwrap().insert("dongle 1".into(), InputAccess::Shared { with: "PipeWire".into() });
    let _running = start(&backend, &[slot(1, "dongle 1", Left)]);
    std::thread::sleep(LOOK * 5);
    assert_eq!(1, backend.opened.load(SeqCst));
    backend.access.lock().unwrap().clear();
    std::thread::sleep(LOOK * 10);
    assert_eq!((2, 1), (backend.opened.load(SeqCst), backend.open_lines.load(SeqCst)), "directly now, once");
}

/// The sound server takes a microphone away without ending the stream.
#[test]
fn a_stream_that_stands_still_is_opened_again() {
    let backend = Arc::new(FakeBackend::new(dongles()));
    backend.plugged_in(&["dongle 1"]);
    let _running = start(&backend, &[slot(1, "dongle 1", Left)]);
    let delivering = backend.callbacks.clone();
    for _ in 0..10 {
        delivering.fetch_add(1, SeqCst);
        std::thread::sleep(LOOK / 2);
    }
    assert_eq!(1, backend.opened.load(SeqCst));
    std::thread::sleep(LOOK * 6);
    assert!(backend.opened.load(SeqCst) > 1);
    assert_eq!(1, backend.open_lines.load(SeqCst), "the old one is closed");
}

/// Windows and macOS: the list can only be read again once nothing is open.
#[test]
fn where_the_system_does_not_say_it_the_list_is_read_once_nothing_is_open() {
    let backend = Arc::new(FakeBackend::new(dongles()));
    let (engine, events) = start(&backend, &[slot(1, "dongle 1", Left)]);
    let dongle = backend.devices.lock().unwrap().remove(0);
    backend.active.store(false, SeqCst);
    assert_eq!([MicEvent::DeviceLost("dongle 1".into())], next(&events, 1, |s| s.level_rms == 0.0)[..]);
    std::thread::sleep(LOOK * 5);
    assert_eq!(["dongle 1"], engine.waiting()[..]);

    backend.active.store(true, SeqCst);
    backend.devices.lock().unwrap().push(dongle);
    assert_eq!(Some(MicEvent::DeviceBack("dongle 1".into())), wait_back(&events));
}

#[test]
fn an_engine_stopped_while_it_waits_opens_nothing_later() {
    let backend = Arc::new(FakeBackend::new(dongles()));
    backend.plugged_in(&[]);
    let (engine, _events) = start(&backend, &[slot(1, "dongle 1", Left)]);
    drop(engine);
    backend.plugged_in(&["dongle 1"]);
    std::thread::sleep(LOOK * 5);
    assert_eq!(0, backend.open_lines.load(SeqCst));
}

fn wait_back(events: &Receiver<MicEvent>) -> Option<MicEvent> {
    (0..60).find_map(|_| events.recv_timeout(WAIT).ok().filter(|e| !matches!(e, MicEvent::Analyzed(_))))
}

/// Between songs the microphones stay open to hear who holds which. A receiver that drops out is quiet, not heard; back,
/// it is heard again as soon as somebody talks into it.
#[test]
fn a_microphone_that_drops_out_is_quiet_and_heard_again_when_it_is_back() {
    use uk_audio::mics::{OwnPitch, VoiceEvent, Voices};
    let backend = Arc::new(FakeBackend::new(dongles()));
    backend.plugged_in(&["dongle 1", "dongle 2"]);
    let (_engine, events) = start(&backend, &[slot(1, "dongle 1", Left), slot(2, "dongle 2", Left)]);
    let mut voices = Voices::new();
    let mut until = |wanted: VoiceEvent, what: &str| {
        let mut devices = vec![];
        for _ in 0..200 {
            match events.recv_timeout(WAIT).unwrap() {
                MicEvent::Analyzed(samples) => {
                    for event in voices.push(&samples) {
                        let same = matches!((event, wanted), (VoiceEvent::Heard { player_id: a, .. }, VoiceEvent::Heard { player_id: b, .. }) if a == b);
                        if event == wanted || same {
                            return (event, devices);
                        }
                    }
                }
                other => devices.push(other),
            }
        }
        panic!("{what}: never; but {devices:?}");
    };
    let heard = VoiceEvent::Heard { player_id: 1, level_db: 0.0, lead_db: None, rise_db: None, own_pitch: OwnPitch::No };
    sing(&backend, "dongle 1");
    let (first, _) = until(heard, "heard");
    assert!(matches!(first, VoiceEvent::Heard { lead_db: Some(lead), .. } if lead > 60.0), "{first:?}");

    backend.plugged_in(&["dongle 2"]);
    let (_, devices) = until(VoiceEvent::Quiet { player_id: 1 }, "quiet while away");
    assert_eq!([MicEvent::DeviceLost("dongle 1".into())], devices[..]);

    backend.plugged_in(&["dongle 1", "dongle 2"]);
    sing(&backend, "dongle 1");
    let (_, devices) = until(heard, "heard again");
    assert_eq!([MicEvent::DeviceBack("dongle 1".into())], devices[..]);
}

/// What the engines of all tests log.
struct Heard;

static HEARD: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

impl log::Log for Heard {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        HEARD.lock().unwrap().push(record.args().to_string());
    }

    fn flush(&self) {}
}

#[test]
fn the_first_block_of_every_stream_is_logged_once() {
    log::set_logger(&Heard).unwrap();
    log::set_max_level(log::LevelFilter::Info);
    let backend = Arc::new(FakeBackend::new(vec![device("first block", 2, 0, 48000.0)]));
    let (_engine, events) = start(&backend, &[slot(1, "first block", Left)]);
    let looks = |stats: LineStats| {
        *backend.stats.lock().unwrap() = stats;
        // What was analyzed before counts for nothing; two that begin after it do.
        while events.try_recv().is_ok() {}
        for _ in 0..3 {
            events.recv_timeout(WAIT).unwrap();
        }
        let heard = HEARD.lock().unwrap();
        heard.iter().filter(|line| line.contains("first block,")).cloned().collect::<Vec<_>>()
    };
    let delivers = |frames, ran_sec, ms| LineStats { frames, ran_sec, first_block_ms: Some(ms), ..LineStats::default() };

    assert!(looks(LineStats::default()).is_empty(), "nothing came yet");
    let first = "Mic delivers: first block, first block 12 ms after its start, 20 ms ago";
    assert_eq!([first], *looks(delivers(960, 0.02, 12.0)));
    assert_eq!([first], *looks(delivers(4800, 0.1, 12.0)));
    let again = "Mic delivers: first block, first block 7 ms after its start, 10 ms ago";
    assert_eq!([first, again], *looks(delivers(480, 0.01, 7.0)), "the device was opened again");
}
