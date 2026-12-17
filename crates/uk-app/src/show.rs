//! The desk and the stage together, running.

use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Weak};
use std::thread;

use uk_audio::AudioBackend;
use uk_core::game::Difficulty;
use uk_store::JsonSettingsStore;
use uk_store::documents::{AppDocument, Document};

use crate::desk::{AudioDesk, DeskEvent, Meter};
use crate::editor_audio::{EditorAudio, Fetch};
use crate::ports::Speakers;
use crate::stage::{SendMessage, Stage, StageEvent, Sung};
use crate::{Notice, core_now_sec};

/// What the app puts in.
pub struct Parts {
    pub backend: Arc<dyn AudioBackend>,
    pub speakers: Arc<dyn Speakers>,
    pub store: JsonSettingsStore,
    /// To a display's window.
    pub send: SendMessage,
    /// How the editor gets the engine's files.
    pub fetch: Fetch,
}

/// What the app is told, one at a time, on a thread of its own. It may call anything in here.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// Ask for [`AudioDesk::view`] again.
    AudioChanged,
    /// About 20 times a second while a microphone is open.
    Meters(Vec<Meter>),
    /// A player has another microphone or none, or was switched on or off: who sings what may have changed.
    PlayersChanged,
    /// Ask for [`Stage::view`] again.
    StageChanged,
    /// The score screen of a song that was sung: [`History::record`](crate::history::History::record) and
    /// [`Ratings::song_sung`](crate::ratings::Ratings::song_sung).
    Sung(Box<Sung>),
    Notice(Notice),
}

/// Everything with sound. Dropping it stops the song and closes the devices.
pub struct Show {
    pub desk: Arc<AudioDesk>,
    pub stage: Arc<Stage>,
    pub editor: Arc<EditorAudio>,
}

enum News {
    Desk(DeskEvent),
    Stage(StageEvent),
}

impl Show {
    pub fn start(parts: Parts, on_event: impl FnMut(Event) + Send + 'static) -> Self {
        let Parts { backend, speakers, store, send, fetch } = parts;
        let app = AppDocument::load(&store);
        // What is said after the thread below has ended interests nobody: the app is closing.
        let (from_desk, news) = channel();
        let from_stage = from_desk.clone();
        let desk = AudioDesk::new(backend.clone(), speakers, store, move |event| drop(from_desk.send(News::Desk(event))));
        let desk = Arc::new(desk);
        let on_stage_event = move |event| drop(from_stage.send(News::Stage(event)));
        let stage = Stage::new(desk.clone(), app.screen_settings(), app.difficulty, core_now_sec, send, on_stage_event);
        let stage = Arc::new(stage);
        let editor = Arc::new(EditorAudio::new(backend, desk.clone(), fetch));
        deliver(news, Arc::downgrade(&desk), Arc::downgrade(&stage), on_event);
        desk.run();
        stage.run();
        Self { desk, stage, editor }
    }

    /// The settings' difficulty: for every player who has none of their own, from the next song.
    pub fn set_difficulty(&self, difficulty: Difficulty) {
        self.desk.set_difficulty_of_all(difficulty);
        self.stage.set_difficulty(difficulty);
    }
}

/// What one has to tell the other goes through here, so that neither calls the other from inside its lock.
fn deliver(news: Receiver<News>, desk: Weak<AudioDesk>, stage: Weak<Stage>, mut on_event: impl FnMut(Event) + Send + 'static) {
    let body = move || {
        for event in news {
            let (Some(desk), Some(stage)) = (desk.upgrade(), stage.upgrade()) else {
                return;
            };
            match event {
                News::Desk(DeskEvent::Changed) => on_event(Event::AudioChanged),
                News::Desk(DeskEvent::Meters(meters)) => on_event(Event::Meters(meters)),
                News::Desk(DeskEvent::Notice(notice)) | News::Stage(StageEvent::Notice(notice)) => {
                    on_event(Event::Notice(notice))
                }
                News::Desk(DeskEvent::PlayersChanged) => {
                    stage.players_changed();
                    on_event(Event::PlayersChanged);
                }
                News::Desk(DeskEvent::GameOutputLost(name)) => stage.output_lost(&name),
                News::Desk(DeskEvent::SyncTest(test)) => stage.set_sync_test(test),
                News::Stage(StageEvent::Sung(sung)) => on_event(Event::Sung(sung)),
                News::Stage(StageEvent::Changed) => {
                    let view = stage.view();
                    desk.set_stage(view.state.can_stop(), view.any_display_open);
                    on_event(Event::StageChanged);
                }
            }
        }
    };
    thread::Builder::new().name("show".into()).spawn(body).expect("the system has a thread left");
}
