//! DJ has no tests for `MicEngine.cs`; these say what its code does.

use std::sync::atomic::Ordering::SeqCst;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use uk_audio::BlockTime;
use uk_audio::mics::{MicEngine, MicEvent, MicSlot};
use uk_core::players::MicBinding;
use uk_core::players::MicChannelSide::{Left, Right};

use crate::support::{FakeBackend, device, interleave, tone};

const WAIT: Duration = Duration::from_secs(2);

fn dongles() -> Vec<uk_audio::AudioDevice> {
    vec![device("dongle 1", 2, 0, 48000.0), device("dongle 2", 2, 0, 48000.0), device("speaker", 0, 2, 48000.0)]
}

fn slot(player_id: i32, device: &str, channel: uk_core::players::MicChannelSide) -> MicSlot {
    MicSlot { player_id, mic: MicBinding::new(device, channel), input_gain: 1.0, threshold: 0.003 }
}

fn start(backend: &FakeBackend, slots: &[MicSlot]) -> (MicEngine, Receiver<MicEvent>) {
    let (send, events) = channel();
    let engine = MicEngine::start(backend, slots, move |event| {
        let _ = send.send(event);
    });
    (engine, events)
}

#[test]
fn two_players_share_one_stream_of_their_dongle() {
    let backend = FakeBackend::new(dongles());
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
            MicEvent::DeviceLost(_) => None,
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
    let (engine, _events) = start(&backend, &[slot(1, "dongle 1", Left), slot(2, "dongle 1", Right), slot(3, "dongle 2", Left)]);

    assert_eq!([1, 2], engine.not_responding());
    assert!(engine.input(1).is_none());
    assert!(engine.input(3).is_some());
}

#[test]
fn missing_refused_and_output_only_devices_are_left_out() {
    let mut backend = FakeBackend::new(dongles());
    backend.refusing.push("dongle 2".into());
    let (engine, _events) = start(&backend, &[slot(1, "gone", Left), slot(2, "speaker", Left), slot(3, "dongle 2", Left)]);

    assert!(!engine.is_running());
    assert!(engine.not_responding().is_empty());
    assert!(engine.inputs().is_empty());
}

#[test]
fn an_unplugged_device_is_reported_once() {
    let backend = FakeBackend::new(dongles());
    let (_engine, events) = start(&backend, &[slot(1, "dongle 1", Left), slot(2, "dongle 1", Right)]);
    backend.active.store(false, SeqCst);

    let lost: Vec<String> = (0..10)
        .filter_map(|_| match events.recv_timeout(WAIT).unwrap() {
            MicEvent::DeviceLost(device) => Some(device),
            MicEvent::Analyzed(_) => None,
        })
        .collect();

    assert_eq!(["dongle 1"], lost[..]);
}

/// The app reacts to a lost mic by stopping everything, from inside the event.
#[test]
fn the_engine_can_be_stopped_from_its_own_event() {
    use std::sync::{Arc, Mutex};
    let backend = FakeBackend::new(dongles());
    let kept: Arc<Mutex<Option<MicEngine>>> = Arc::default();
    let (inside, (done, stopped)) = (kept.clone(), channel());
    let engine = MicEngine::start(&backend, &[slot(1, "dongle 1", Left)], move |_| {
        if let Some(engine) = inside.lock().unwrap().take() {
            drop(engine);
            let _ = done.send(());
        }
    });
    *kept.lock().unwrap() = Some(engine);

    stopped.recv_timeout(WAIT).expect("no deadlock");
    assert_eq!(0, backend.open_lines.load(SeqCst));
}
