//! The places phones take at the desk.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

use uk_app::desk::AudioDesk;
use uk_app::ports::Microphones;
use uk_audio::clock::now_us;
use uk_audio::phones::{PhoneBackend, WithPhones, device_id};
use uk_core::players::{MicBinding, MicChannelSide, PlayerConfig};
use uk_store::JsonSettingsStore;
use uk_store::documents::{Document, PlayersDocument};

use crate::room::{Boxes, Room, mic, speaker};

struct Phoned {
    desk: AudioDesk,
    phones: Arc<PhoneBackend>,
    room: Arc<Room>,
    folder: tempfile::TempDir,
}

/// A desk whose computer has `mics` microphones set up and plugged in, and phones beside it.
fn phoned(mics: usize) -> Phoned {
    let folder = tempfile::tempdir().unwrap();
    let store = JsonSettingsStore::new(folder.path());
    let players = (1..=4)
        .map(|id| PlayerConfig {
            mic: (id as usize <= mics).then(|| MicBinding::new(format!("Mic {id}"), MicChannelSide::Mono)),
            ..PlayerConfig::new(id)
        })
        .collect();
    PlayersDocument { players }.save(&store).unwrap();
    let mut devices: Vec<_> = (1..=mics).map(|id| mic(&format!("Mic {id}"), 1)).collect();
    devices.push(speaker("Built-in"));
    let room = Room::with(devices);
    let phones = PhoneBackend::start();
    let backend = Arc::new(WithPhones { computer: room.clone(), phones: phones.clone() });
    let desk = AudioDesk::new(backend, Boxes::with(&["Built-in"]), store, |_| {});
    desk.look_at_speakers();
    Phoned { desk, phones, room, folder }
}

impl Phoned {
    /// A phone sends its first message: a question about the time.
    fn comes(&self, id: &str) {
        let mut question = vec![3, 0, 0, 0, 0, 0, 0, 0];
        question.extend(1f64.to_le_bytes());
        self.phones.take(id, 48_000.0, &question).unwrap();
        self.desk.phones_changed();
    }

    fn place(&self, id: &str) -> Option<i32> {
        self.desk.phone_place(&device_id(id)).0
    }

    /// The places somebody can sing into now.
    fn usable(&self) -> Vec<i32> {
        self.desk.floor_players().iter().filter(|player| player.active).map(|player| player.id).collect()
    }

    fn file(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.folder.path().join(name)).ok()
    }
}

#[test]
fn with_every_microphone_switched_off_for_tonight_a_phone_is_the_one_to_sing_into() {
    let room = phoned(4);
    for id in 1..=4 {
        room.desk.set_active(id, false).unwrap();
    }
    assert_eq!(room.usable(), [0; 0]);
    let players = room.file("players.json");

    room.comes("abc");

    assert_eq!(room.place("abc"), Some(5));
    assert_eq!(room.usable(), [5]);
    // What an older version of the app reads is as it was
    assert_eq!(room.file("players.json"), players);
    assert_eq!(room.file("players-more.json"), None);
}

#[test]
fn a_phone_needs_no_microphone_set_up_and_leaves_nothing_in_its_place() {
    let room = phoned(0);
    room.comes("abc");
    assert_eq!((room.place("abc"), room.usable()), (Some(5), vec![5]));
    assert!(room.desk.set_mic(5, None).is_err(), "a phone's place is not given away");

    room.desk.forget_phone(&device_id("abc"));
    assert_eq!(room.place("abc"), None);
    assert_eq!(room.usable(), [0; 0]);
    assert_eq!(room.desk.floor_players().len(), 4);
}

#[test]
fn eight_phones_find_eight_places_and_a_ninth_none() {
    let room = phoned(0);
    for n in 1..=8 {
        room.comes(&format!("phone{n}"));
    }
    let places: Vec<_> = (1..=8).map(|n| room.place(&format!("phone{n}"))).collect();
    assert_eq!(places, [5, 6, 7, 8, 1, 2, 3, 4].map(Some));
    assert_eq!(room.usable(), [1, 2, 3, 4, 5, 6, 7, 8]);
    assert!(!room.desk.phone_place(&device_id("phone9")).1);
}

#[test]
fn phones_stand_beside_the_microphones_there_are() {
    let room = phoned(2);
    room.comes("abc");
    room.comes("def");
    assert_eq!((room.place("abc"), room.place("def")), (Some(5), Some(6)));
    assert_eq!(room.usable(), [1, 2, 5, 6]);
}

#[test]
fn of_those_who_sing_the_desk_names_the_phones_that_send_nothing() {
    let room = phoned(1);
    room.comes("abc");
    room.comes("def");
    room.desk.start(&[1, 5]);
    assert_eq!(room.desk.silent(), [5], "it has sent no sound, and the other phone does not sing");
    let mut block = vec![1, 0, 1, 0, 1, 0, 0, 0];
    block.extend([0f64, 20.0].iter().flat_map(|n| n.to_le_bytes()));
    block.extend([0, 0]);
    room.phones.take("abc", 48_000.0, &block).unwrap();
    assert!(room.desk.silent().is_empty());
    room.desk.stop();
    assert!(room.desk.silent().is_empty());
}

#[test]
fn a_phone_is_in_the_speakers_like_any_microphone_as_loud_as_it_is_mixed() {
    let phoned = phoned(0);
    phoned.comes("abc");
    phoned.desk.start(&[5]);
    phoned.phones.tell("abc", true, true, false);
    let stop = Arc::new(AtomicBool::new(false));
    let sings = {
        let (phones, stop) = (phoned.phones.clone(), stop.clone());
        // A phone that sings loudly in real time, block after block
        std::thread::spawn(move || {
            let began = Instant::now();
            for n in 0u32.. {
                std::thread::sleep(Duration::from_millis(u64::from(n + 1) * 20).saturating_sub(began.elapsed()));
                if stop.load(Relaxed) {
                    break;
                }
                let mut block = vec![1, 0, 0xc0, 3, 1, 0, 0, 0];
                block.extend([f64::from(n) * 960.0, now_us() / 1e3].iter().flat_map(|n| n.to_le_bytes()));
                let sine = |k: u32| (0.4 * (std::f64::consts::TAU * 440.0 * f64::from(n * 960 + k) / 48_000.0).sin() * 32767.0) as i16;
                block.extend((0..960).flat_map(|k| sine(k).to_le_bytes()));
                let now = (now_us() / 1e3).to_le_bytes();
                let synced = [&[2, 0, 0, 0, 0, 0, 0, 0][..], &now, &now, &now].concat();
                phones.take("abc", 48_000.0, &[synced, block].concat()).unwrap();
            }
        })
    };
    let loudness = || {
        std::thread::sleep(Duration::from_millis(300));
        phoned.room.loudness(150)
    };
    let full = loudness();
    // A new microphone's gain and MIX, 0.8 each
    assert!((0.23..=0.28).contains(&full), "{full}");
    phoned.desk.set_mix_gain(5, 0.5).unwrap();
    let half = loudness();
    assert!((half - full / 2.0).abs() < 0.05, "{half} of {full}");
    phoned.desk.voices_gain(0.0);
    assert_eq!(loudness(), 0.0);
    phoned.desk.voices_gain(1.0);
    phoned.desk.set_mix_muted(5, true).unwrap();
    assert_eq!(loudness(), 0.0);
    phoned.desk.set_mix_muted(5, false).unwrap();
    assert!(loudness() > 0.1);
    // Not asked to send any more: its song is over for it
    phoned.phones.tell("abc", false, false, false);
    assert_eq!(loudness(), 0.0);
    stop.store(true, Relaxed);
    sings.join().unwrap();
}
