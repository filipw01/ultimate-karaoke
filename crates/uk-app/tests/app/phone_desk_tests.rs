//! The places phones take at the desk.

use std::sync::Arc;

use uk_app::desk::AudioDesk;
use uk_app::ports::Microphones;
use uk_audio::phones::{PhoneBackend, WithPhones, device_id};
use uk_core::players::{MicBinding, MicChannelSide, PlayerConfig};
use uk_store::JsonSettingsStore;
use uk_store::documents::{Document, PlayersDocument};

use crate::room::{Boxes, Room, mic, speaker};

struct Phoned {
    desk: AudioDesk,
    phones: Arc<PhoneBackend>,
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
    let backend = Arc::new(WithPhones { computer: room, phones: phones.clone() });
    let desk = AudioDesk::new(backend, Boxes::with(&["Built-in"]), store, |_| {});
    desk.look_at_speakers();
    Phoned { desk, phones, folder }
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
