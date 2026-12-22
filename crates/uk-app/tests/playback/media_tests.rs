use uk_app::ports::{Channel, Speakers};
use uk_store::documents::ChannelOutput;

use crate::party::{party, song};

#[test]
fn a_list_with_nothing_but_the_systems_choice_could_not_be_read() {
    assert_eq!(party().media.list(), None);
}

#[test]
fn songs_play_where_and_as_loud_as_they_are_told() {
    let party = party();
    party.load(&song("one"));
    party.playback.preview().load_video("abcdefghijk", &crate::preview_tests::youtube_that_says("?"), false).unwrap();
    let output = |device: &str, offset: i32, gain: f64| ChannelOutput {
        mpv_device_id: device.into(),
        device_channels: 4,
        channel_offset: offset,
        gain,
        ..ChannelOutput::default()
    };

    party.media.route(Channel::Game, &output("hall", 0, 0.8));

    let (game, preview) = (party.factory.player("game-audio").get(), party.factory.player("editor-audio").get());
    assert_eq!((game.device.as_str(), game.routing, game.volume), ("hall", (4, 0), 0.8));
    assert_eq!((preview.device.as_str(), preview.routing, preview.volume), ("hall", (4, 0), 0.8));
    // The music between the songs: the same speakers, quieter.
    assert_eq!((party.media.music.device().as_str(), party.media.music.gain()), ("hall", 0.8 * 0.75));
}
