use std::path::Path;
use std::sync::Arc;

use chrono::Utc;
use uk_core::localization::text;
use uk_core::songbook::{NewRequest, SongbookCatalog};
use uk_core::songs::Song;
use uk_core::songs::ultrastar_parser::parse_header;
use uk_songbook::{
    BackgroundAction, DjCommand, DjRefused, DjState, GuestRefusal, GuestSong, GuestState, PhoneAudioSource, SongbookBackend,
};
use uk_store::SidecarLocator;

use super::host::{PartyHost, SongLibrary};
use super::offer::Offer;
use super::{OnNews, SongbookNews, dj};
use crate::Notice;

/// How many songs of the queue guests see.
const SHOWN: usize = 5;

/// Answers the songbook's server from the library and the party.
pub struct Backend<H> {
    pub(super) host: Arc<H>,
    pub(super) offer: Offer,
    sidecars: SidecarLocator,
    on_news: OnNews,
}

impl<H: PartyHost> Backend<H> {
    pub(super) fn new(host: Arc<H>, sidecars: SidecarLocator, on_news: OnNews) -> Self {
        Self { offer: Offer::new(&host.marks()), host, sidecars, on_news }
    }

    pub(super) fn playable(&self, song_id: &str) -> Option<Song> {
        self.offer.playable(self.host.library(), song_id)
    }

    fn guest_song(&self, song: &Song) -> GuestSong {
        GuestSong::new(song, self.host.library().source_label(&song.source_id))
    }

    /// The sound of the file, or else of the video.
    fn file_of(&self, song: &Song, ffmpeg: &Path) -> Option<PhoneAudioSource> {
        let folder = self.host.library().source_folder(&song.source_id).filter(|_| song.usdb_id.is_none())?;
        let files = [&song.audio_path, &song.video_path].into_iter().flatten();
        files.filter_map(|file| PhoneAudioSource::local(ffmpeg, &folder, Path::new(file))).next()
    }

    async fn video_of(&self, song: &Song) -> Option<String> {
        let known = song.youtube_id.clone().filter(|id| !id.trim().is_empty());
        match song.usdb_id {
            Some(usdb_id) if known.is_none() => parse_header(&self.host.usdb_text(usdb_id, song.usdb_mtime).await?).youtube_id,
            _ => known,
        }
    }
}

impl<H: PartyHost> SongbookBackend for Backend<H> {
    fn library_version(&self) -> u64 {
        self.offer.version()
    }

    fn catalog(&self) -> SongbookCatalog {
        self.offer.catalog(self.host.library())
    }

    async fn guest_state(&self, client_id: Option<&str>) -> GuestState {
        let songs = self.offer.songs(self.host.library());
        let background = self.host.background();
        self.host.look(|party| {
            party.viewed(|view| GuestState {
                // From the countdown until it is over
                now_playing: party.on_stage.filter(|_| party.playback.can_stop()).map(|song| self.guest_song(song)),
                queue: party.queue.iter().skip(party.next_index()).take(SHOWN).map(|row| self.guest_song(row.song)).collect(),
                song_count: songs.len(),
                mine: client_id.map(|id| party.desk.mine(id, view, |id| songs.find(id).cloned())).unwrap_or_default(),
                taken: party.desk.taken(view),
                background_track: background.track,
                background_enabled: background.enabled,
            })
        })
    }

    async fn request(&self, song_id: &str, guest: &str, client_id: &str) -> Result<(), GuestRefusal> {
        let song = self.playable(song_id).ok_or(GuestRefusal::UnknownSong)?;
        let new = NewRequest { song_id, guest, client_id };
        self.host.change_requests(|desk, view| desk.request(new, Utc::now(), view))?;
        (self.on_news)(SongbookNews::NewRequest(Notice::info(
            text::format("songbook.wants_to_sing", "{0} wants to sing", &[guest.into()]),
            format!("{} – {}", song.artist, song.title),
        )));
        Ok(())
    }

    async fn cancel(&self, request_id: &str, client_id: &str) -> bool {
        self.host.change_requests(|desk, _| desk.cancel(request_id, client_id))
    }

    /// The phone names a song, never a file or an address.
    async fn phone_audio(&self, song_id: &str) -> Option<PhoneAudioSource> {
        let (song, ffmpeg) = (self.playable(song_id)?, self.sidecars.ffmpeg()?);
        if let Some(file) = self.file_of(&song, &ffmpeg) {
            return Some(file);
        }

        let sound = self.host.youtube_sound(&self.video_of(&song).await?).await?;
        Some(PhoneAudioSource::online(ffmpeg, sound.url, sound.headers))
    }

    async fn change_background(&self, action: BackgroundAction) {
        self.host.change_background(action);
    }

    async fn dj_state(&self) -> DjState {
        dj::state(self)
    }

    async fn dj_command(&self, command: DjCommand) -> Result<(), DjRefused> {
        match dj::settle(self, command)? {
            Some(command) => self.host.run(command).await,
            None => Ok(()),
        }
    }
}
