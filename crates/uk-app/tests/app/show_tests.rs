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
fn a_song_goes_on_without_a_microphone_that_drops_out() {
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
    let notices = || {
        let events = events.lock().unwrap();
        events.iter().filter_map(|e| if let Event::Notice(n) = e { Some(n.title.clone()) } else { None }).collect::<Vec<_>>()
    };
    until("the DJ knows", || notices() == ["Microphone disconnected"]);
    until("its stream is closed", || !room.open().contains(&"SingStar".to_owned()));
    room.plug_in_again("SingStar");
    until("it is open again", || room.open().contains(&"SingStar".to_owned()));
    until("the DJ knows", || notices() == ["Microphone disconnected", "Microphone back"]);
    let view = show.stage.view();
    assert_eq!((PlaybackState::Playing, true), (view.state, view.any_display_open));
    assert!(show.desk.view().input.players[0].mic.is_some());
}
