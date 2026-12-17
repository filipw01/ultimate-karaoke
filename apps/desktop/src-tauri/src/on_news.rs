//! What the sound has to say, passed on. Each function returns at once: the callers hold locks.

use tauri::AppHandle;
use uk_app::playback::PlaybackEvent;
use uk_app::{Event, NoticeKind as CoreNoticeKind};

use crate::desktop::{Notice, NoticeKind, send};
use crate::displays;

pub fn show(app: &AppHandle, event: Event) {
    match event {
        Event::AudioChanged => log::debug!("the desk changed"),
        Event::Meters(_) => {}
        Event::PlayersChanged => displays::players_changed(app),
        Event::StageChanged => displays::stage_changed(app),
        Event::Notice(uk_app::Notice { kind, title, detail }) => {
            let kind = match kind {
                CoreNoticeKind::Info => NoticeKind::Info,
                CoreNoticeKind::Warning => NoticeKind::Warning,
            };
            send(app, Notice { kind, title, detail });
        }
    }
}

pub fn playback(app: &AppHandle, event: PlaybackEvent) {
    match event {
        PlaybackEvent::Changed => displays::song_changed(app),
        PlaybackEvent::PreviewChanged => log::debug!("the preview changed"),
        PlaybackEvent::Stopped { title, problem } => log::warn!("{title} broke off: {}", problem.reasons.join(" ")),
    }
}

pub fn music(_: &AppHandle) {
    log::debug!("the music changed");
}

/// Who is on which open display ([`displays::placed`]), or whether there are any. On the displays' own thread.
pub fn displays(_: &AppHandle) {
    log::debug!("the displays changed");
}
