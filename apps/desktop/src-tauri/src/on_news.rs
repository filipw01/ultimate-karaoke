//! What the sound has to say, passed on: to the party, to the page, to the game. The callers hold locks, so everything
//! that asks them something goes over a thread of its own, in order.

use std::sync::Mutex;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};
use uk_app::playback::{PlaybackEvent, Problem};
use uk_app::{Event, Sung};
use uk_audio::mics::VoiceEvent;
use uk_core::localization::text;
use uk_core::playback::PlaybackState;

use crate::audio::{AudioChanged, LevelMeters};
use crate::desktop::{Desktop, lock, send, send_notice};
use crate::game;
use crate::history::{song_starts, sung, tell_sessions};
use crate::player::{PreviewChanged, preview_card, tell_card};
use crate::sound::{MusicChanged, Sound, sound};
use crate::youtube::tell_failure;

/// A video that has no picture after this long has none.
const PICTURE_COMES_WITHIN: Duration = Duration::from_secs(15);
const LOOK_FOR_IT_EVERY: Duration = Duration::from_millis(100);

#[derive(PartialEq)]
enum News {
    Audio,
    Players,
    Stage,
    Song,
    Preview,
    Music,
    Sung(Box<Sung>),
    Stopped(Box<(String, Problem)>),
    Voice(VoiceEvent),
}

pub struct Passing(Mutex<Sender<News>>);

/// Before the sound starts: it may have something to say at once.
pub fn start(app: &AppHandle) {
    let (tell, told) = channel();
    app.manage(Passing(tell.into()));
    let app = app.clone();
    std::thread::Builder::new().name("news".into()).spawn(move || pass_on(&app, told)).expect("the system has a thread left");
}

/// The sound and the game are there: what they said until now may have met nobody.
pub fn look_at_all(app: &AppHandle) {
    for news in [News::Players, News::Stage, News::Audio, News::Preview, News::Music] {
        tell(app, news);
    }
}

fn tell(app: &AppHandle, news: News) {
    if let Some(passing) = app.try_state::<Passing>() {
        // Nobody listens any more while the app closes
        let _ = lock(&passing.0).send(news);
    }
}

pub fn show(app: &AppHandle, event: Event) {
    match event {
        Event::AudioChanged => tell(app, News::Audio),
        Event::Meters(meters) => {
            if let Some(page) = app.try_state::<LevelMeters>() {
                page.heard(meters);
            }
        }
        Event::PlayersChanged => tell(app, News::Players),
        Event::StageChanged => {
            game::stage_changed(app);
            tell(app, News::Stage);
        }
        Event::Sung(sung) => tell(app, News::Sung(sung)),
        Event::Notice(notice) => send_notice(app, notice),
        Event::Voice(voice) => tell(app, News::Voice(voice)),
    }
}

pub fn playback(app: &AppHandle, event: PlaybackEvent) {
    match event {
        PlaybackEvent::Changed => {
            game::song_changed(app);
            tell(app, News::Song);
        }
        PlaybackEvent::PreviewChanged => tell(app, News::Preview),
        PlaybackEvent::Stopped { title, problem } => tell(app, News::Stopped(Box::new((title, problem)))),
    }
}

/// Another song, none, or switched on or off. The phones ask for it themselves.
pub fn music(app: &AppHandle) {
    tell(app, News::Music);
}

fn pass_on(app: &AppHandle, told: Receiver<News>) {
    let mut state = None;
    let mut picture_until: Option<Instant> = None;
    loop {
        let news = match picture_until {
            None => told.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(_) => told.recv_timeout(LOOK_FOR_IT_EVERY),
        };
        let mut all = match news {
            Ok(first) => vec![first],
            Err(RecvTimeoutError::Timeout) => vec![],
            Err(RecvTimeoutError::Disconnected) => return,
        };
        all.extend(told.try_iter());
        // The newest state is asked for, so saying it once is enough
        let mut once: Vec<News> = Vec::new();
        for news in all {
            if !once.contains(&news) {
                once.push(news);
            }
        }
        let Ok(sound) = sound(app) else {
            picture_until = None;
            continue;
        };
        let desktop = app.state::<Desktop>();
        for news in once {
            if news == News::Preview {
                picture_until = Some(Instant::now() + PICTURE_COMES_WITHIN);
            }
            pass(app, &desktop, &sound, news, &mut state);
        }
        if let Some(until) = picture_until {
            let is_there = game::shows_video(app, game::VideoOf::Preview);
            if is_there {
                send(app, PreviewChanged(preview_card(app, &sound)));
            }
            if is_there || Instant::now() > until {
                picture_until = None;
            }
        }
    }
}

fn pass(app: &AppHandle, desktop: &Desktop, sound: &Sound, news: News, state: &mut Option<PlaybackState>) {
    let change = |change: &dyn Fn(&mut crate::party::Party)| {
        if let Err(e) = desktop.change_party(app, |party| {
            change(party);
            Ok(())
        }) {
            log::warn!("The party could not be saved: {e}");
        }
    };
    match news {
        News::Audio => send(app, AudioChanged(sound.show.desk.view())),
        News::Players => {
            change(&|party| party.set_players(sound.show.desk.floor_players()));
            tell_sessions(app, desktop, sound);
        }
        News::Stage => {
            let now = sound.show.stage.view().state;
            desktop.books.ratings.stage_changed(now);
            let was = state.replace(now);
            let singing = |s: Option<PlaybackState>| {
                matches!(s, Some(PlaybackState::Countdown | PlaybackState::Playing | PlaybackState::Paused))
            };
            if singing(Some(now)) && !singing(was) {
                song_starts(app, desktop, sound);
            }
            if was != Some(now) {
                // Tells the card as well
                // As it is by now: a phone may have taken the start back meanwhile
                change(&|party| party.stage_is(sound.show.stage.view().state));
            } else {
                tell_card(app, desktop);
            }
        }
        News::Song => tell_card(app, desktop),
        News::Sung(song) => sung(app, desktop, sound, *song),
        News::Music => {
            // The room sounds different now
            sound.show.desk.reset_voices();
            send(app, MusicChanged(sound.music.view()));
        }
        News::Preview => {
            sound.show.desk.reset_voices();
            send(app, PreviewChanged(preview_card(app, sound)));
        }
        News::Voice(voice) => {
            if let Err(e) = desktop.change_party(app, |party| Ok(party.hear(&voice))) {
                log::warn!("The party could not be saved: {e}");
            }
        }
        News::Stopped(stopped) => {
            let (title, problem) = *stopped;
            log::warn!(
                "{title} broke off: {}\n{}",
                problem.text().replace('\n', " "),
                problem.details.as_deref().unwrap_or_default()
            );
            tell_failure(app, &text::get("playback.stopped", "Playback stopped"), &problem);
        }
    }
}
