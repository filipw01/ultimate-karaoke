use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use uk_media::{ChannelKind, MediaChannel, OutputDevice, PlayerEvent, PlayerFactory, outputs};
use uk_store::documents::ChannelOutput;

use crate::lock;
use crate::ports::{Channel, Speaker, Speakers};

/// mpv's volume is cubic: half of it is about 18 dB less.
const MUSIC_OF_GAME: f64 = 0.5;

/// The channels, for as long as the app runs, all with one factory so that they share YouTube's lookups. It is the desk's
/// list of speakers.
pub struct Media {
    pub game: Arc<MediaChannel>,
    pub preview: Arc<MediaChannel>,
    /// Between the songs, on the game's speakers.
    pub music: Arc<MediaChannel>,
    pub(super) news: Sender<News>,
    pub(super) received: Mutex<Option<Receiver<News>>>,
    between: Mutex<f64>,
    offered: Mutex<Vec<OutputDevice>>,
}

/// What happened by itself.
pub(super) enum News {
    Player(ChannelKind, PlayerEvent),
    /// Whether the game's picture is there.
    HasVideo(bool),
    Closed,
}

impl Media {
    pub fn between_gain(&self, master: f64, gain: f64) {
        *lock(&self.between) = gain;
        self.music.set_gain(master * gain);
    }

    pub fn new(factory: Arc<dyn PlayerFactory>) -> Arc<Self> {
        let (news, received) = channel();
        let channel = |kind| {
            let news = news.clone();
            // Nobody listens any more when the app closes.
            Arc::new(MediaChannel::new(kind, factory.clone(), move |event| drop(news.send(News::Player(kind, event)))))
        };
        Arc::new(Self {
            game: channel(ChannelKind::Game),
            preview: channel(ChannelKind::Preview),
            music: channel(ChannelKind::Background),
            received: Mutex::new(Some(received)),
            between: Mutex::new(MUSIC_OF_GAME),
            offered: Mutex::default(),
            news,
        })
    }
}

impl Speakers for Media {
    fn list(&self) -> Option<Vec<Speaker>> {
        let offered = self.game.list_audio_devices();
        let speakers: Vec<Speaker> = offered.iter().filter(|d| d.id != ChannelOutput::SYSTEM_DEFAULT).map(speaker).collect();
        *lock(&self.offered) = offered;
        // Even a computer without any has the sound server's dummy. An empty list is one that could not be read.
        (!speakers.is_empty()).then_some(speakers)
    }

    fn system_default(&self) -> Option<String> {
        let offered = lock(&self.offered).clone();
        outputs::system_default_output(&offered).map(|device| device.id.clone())
    }

    fn route(&self, channel: Channel, output: &ChannelOutput) {
        let channels = |n: i32| u32::try_from(n).unwrap_or(0);
        let play_on = |channel: &MediaChannel, gain: f64| {
            channel.set_routing(&output.mpv_device_id, channels(output.device_channels), channels(output.channel_offset));
            channel.set_gain(gain);
        };
        match channel {
            Channel::Game => {
                play_on(&self.game, output.gain);
                play_on(&self.music, output.gain * *lock(&self.between));
            }
            Channel::Preview => play_on(&self.preview, output.gain),
        }
    }
}

fn speaker(device: &OutputDevice) -> Speaker {
    Speaker {
        id: device.id.clone(),
        name: device.name.clone(),
        kind: device.kind,
        sink: outputs::sound_server_sink(&device.id).map(str::to_owned),
    }
}
