use std::sync::{Arc, Mutex};

use uk_app::rehearsal::{SilentPlayer, VirtualClock};
use uk_app::{Event, Parts, Show};
use uk_core::displays::DisplayId::Beamer1;
use uk_core::game::Singer;
use uk_core::playback::PlaybackState;
use uk_core::players::{MicBinding, MicChannelSide, PlayerConfig};
use uk_core::songs::Song;
use uk_core::songs::ultrastar_parser::{parse_notes, parse_song};
use uk_store::JsonSettingsStore;
use uk_store::documents::{Document, PlayersDocument};

use crate::room::{Boxes, Room, mic, speaker, until};

#[test]
fn a_microphone_unplugged_in_the_song_ends_it_everywhere() {
    let folder = tempfile::tempdir().unwrap();
    let store = JsonSettingsStore::new(folder.path());
    let mut players: Vec<PlayerConfig> = (1..=4).map(PlayerConfig::new).collect();
    players[0].mic = Some(MicBinding::new("SingStar", MicChannelSide::Left));
    PlayersDocument { players }.save(&store).unwrap();
    let room = Room::with(vec![mic("SingStar", 2), speaker("Built-in")]);
    let events: Arc<Mutex<Vec<Event>>> = Arc::default();
    let heard = events.clone();
    let parts = Parts {
        backend: room.clone(),
        speakers: Boxes::with(&["Built-in"]),
        store,
        send: Box::new(|_, _| {}),
        fetch: Arc::new(|_, _| Err("no engine".into())),
    };
    let show = Show::start(parts, move |event| heard.lock().unwrap().push(event));
    let text = "#TITLE:T\n#ARTIST:A\n#MP3:a.mp3\n#BPM:120\n: 0 400 0 la\nE\n";
    let song = Song { notes: Some(parse_notes(text)), ..parse_song("/a.txt", "a", text).unwrap() };
    show.stage.set_assignments(vec![(Beamer1, vec![1])]);
    show.stage.open_display(Beamer1);
    show.stage.set_singers(vec![Singer { player_id: 1, voice: 0 }]);
    show.stage.load(song, Arc::new(SilentPlayer::new(VirtualClock::default(), Some(60.0)))).unwrap();
    show.stage.play();
    until("the microphone is open", || room.open().contains(&"SingStar".to_owned()));
    until("the desk knows", || show.desk.view().output.sync_test_blocked.is_some());
    until("the song plays", || show.stage.view().state == PlaybackState::Playing);
    room.unplug("SingStar");
    until("it is over", || show.stage.view().state == PlaybackState::Loaded);
    until("the displays should close", || events.lock().unwrap().contains(&Event::CloseDisplays));
    until("the player has none", || show.desk.view().input.players[0].mic.is_none());
    let notices = || events.lock().unwrap().iter().filter(|e| matches!(e, Event::Notice(_))).count();
    until("the DJ knows", || notices() == 1);
    until("everything is closed", || room.open().is_empty());
}
