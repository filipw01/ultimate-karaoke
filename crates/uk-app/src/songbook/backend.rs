use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use chrono::Utc;
use uk_core::localization::text;
use uk_core::players::{EveningSingers, NextSinger};
use uk_core::songbook::{NewRequest, RatingRound, SongbookCatalog};
use uk_core::songs::Song;
use uk_songbook::{
    BackgroundAction, DjCommand, DjRefused, DjState, GameCommand, GameSwitches, GuestRating, GuestRefusal, GuestSong,
    GuestState, MicCommand, MicRefused, MicsNow, PhoneAudio, PhoneSession, PhoneSessionSummary, Preview, QueueAdd,
    QueueRefused, RatingCard, SingerChange, SingerRefused, SongbookBackend,
};

use super::host::{PartyHost, SongLibrary};
use super::offer::Offer;
use super::phone_sounds::PhoneSounds;
use super::{OnNews, SongbookNews, dj};
use crate::Notice;

/// How many songs of the queue guests see.
const SHOWN: usize = 5;

/// Answers the songbook's server from the library and the party.
pub struct Backend<H> {
    pub(super) host: Arc<H>,
    pub(super) offer: Offer,
    pub(super) sounds: Arc<PhoneSounds<H>>,
    on_news: OnNews,
}

impl<H: PartyHost> Backend<H> {
    pub(super) fn new(host: Arc<H>, ffmpeg: Option<PathBuf>, previews: PathBuf, on_news: OnNews) -> Self {
        let sounds = Arc::new(PhoneSounds::new(host.clone(), ffmpeg, previews));
        Self { offer: Offer::new(&host.marks()), host, sounds, on_news }
    }

    pub(super) fn playable(&self, song_id: &str) -> Option<Song> {
        self.offer.playable(self.host.library(), song_id)
    }

    fn guest_song(&self, song: &Song) -> GuestSong {
        GuestSong::new(song, self.host.library().source_label(&song.source_id))
    }

    /// The song phones may rate, with this one's earlier stars.
    pub(super) fn rating_card(&self, client_id: Option<&str>) -> Option<RatingCard> {
        let ratings = self.host.ratings();
        let RatingRound { id, song } = ratings.round()?;
        let mine = client_id.and_then(|client| ratings.of(&song.id, client));
        Some(RatingCard {
            round: id,
            liked: mine.as_ref().and_then(|mine| mine.liked),
            accuracy: mine.and_then(|mine| mine.accuracy),
            song_id: song.id,
            title: song.title,
            artist: song.artist,
        })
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
        let (background, rating) = (self.host.background(), self.rating_card(client_id));
        self.host.look(|party| {
            party.viewed(|view| GuestState {
                // From the countdown until it is over
                now_playing: party.on_stage.filter(|_| party.playback.can_stop()).map(|song| self.guest_song(song)),
                queue: party.queue.iter().skip(party.next_index()).take(SHOWN).map(|row| self.guest_song(row.song)).collect(),
                song_count: songs.len(),
                mine: client_id.map(|id| party.desk.mine(id, view, |id| songs.find(id).cloned())).unwrap_or_default(),
                taken: party.desk.taken(view),
                rating,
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

    /// The phone names a song, never a file or an address. Only what guests are offered.
    async fn preview(&self, song_id: &str) -> Preview {
        match self.playable(song_id) {
            Some(song) => self.sounds.preview(song).await,
            None => Preview::None,
        }
    }

    async fn phone_audio(&self, song_id: &str) -> PhoneAudio {
        let Some(song) = self.playable(song_id) else { return PhoneAudio::None };
        let folder = self.host.library().source_folder(&song.source_id).filter(|_| song.usdb_id.is_none());
        self.sounds.whole_song(&song, folder.as_deref()).await
    }

    async fn rate(&self, song_id: &str, client_id: &str, liked: Option<i32>, accuracy: Option<i32>) -> bool {
        let is_open = self.host.ratings().rate(song_id, client_id, liked, accuracy);
        if is_open {
            self.host.rated();
        }
        is_open
    }

    async fn rating(&self, song_id: &str) -> GuestRating {
        let summary = self.host.ratings().summary_of(song_id);
        summary.map(|summary| GuestRating { count: summary.count, liked: summary.liked }).unwrap_or_default()
    }

    async fn change_background(&self, action: BackgroundAction) {
        self.host.change_background(action);
    }

    async fn dj_state(&self, client_id: Option<&str>) -> DjState {
        dj::state(self, client_id)
    }

    async fn dj_command(&self, command: DjCommand) -> Result<(), DjRefused> {
        match dj::settle(self, command)? {
            Some(command) => self.host.run(command).await,
            None => Ok(()),
        }
    }

    async fn sessions(&self) -> Vec<PhoneSession> {
        self.host.history().on_phone()
    }

    async fn session_summary(&self, id: i64) -> Option<PhoneSessionSummary> {
        self.host.history().summary_on_phone(id)
    }

    fn tv_controls_visible(&self) -> Option<bool> {
        self.host.tv_controls_visible()
    }

    async fn room(
        &self,
        request: uk_songbook::room::Request,
    ) -> Result<Vec<uk_songbook::room::Section>, uk_songbook::room::Refused> {
        self.host.room(request).await
    }

    fn difficulty(&self) -> uk_core::game::Difficulty {
        self.host.difficulty()
    }

    async fn evening(&self) -> EveningSingers {
        self.host.evening()
    }

    async fn change_singers(&self, change: SingerChange) -> Result<String, SingerRefused> {
        self.host.change_singers(change)
    }

    async fn microphones(&self) -> MicsNow {
        self.host.microphones()
    }

    async fn mic_command(&self, command: MicCommand) -> Result<(), MicRefused> {
        self.host.mic_command(command)
    }

    async fn queue_singers(&self) -> HashMap<String, Vec<NextSinger>> {
        self.host.queue_singers()
    }

    async fn game_switches(&self) -> GameSwitches {
        self.host.game_switches()
    }

    /// Restart and skip as the TV's pause screen does them, hiding by the game; seeking as the DJ's skip.
    async fn game_command(&self, command: GameCommand) -> Result<(), DjRefused> {
        match command {
            GameCommand::Restart
            | GameCommand::Keep(_)
            | GameCommand::SkipSong
            | GameCommand::HideNotes(_)
            | GameCommand::HidePoints(_)
            | GameCommand::SetVolume(_) => self.host.game_command(command).await,
            GameCommand::SeekTo(sec) => self.dj_command(DjCommand::SkipTo(sec)).await,
        }
    }

    /// Only songs guests are offered.
    async fn add_to_queue(&self, add: QueueAdd) -> Result<(), QueueRefused> {
        let song = self.playable(&add.song_id).ok_or(QueueRefused::UnknownSong)?;
        self.host.add_to_queue(song, add)
    }
}
