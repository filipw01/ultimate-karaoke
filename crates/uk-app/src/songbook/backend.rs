use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use chrono::Utc;
use uk_core::players::{EveningSingers, NextSinger};
use uk_core::songbook::{NewRequest, RatingRound, SongbookCatalog};
use uk_core::songs::Song;
use uk_songbook::{
    AllNumbers, BackgroundAction, COVERS_CAP_BYTES, Cover, CoverFile, CoverWidth, Covers, EveningNotEnded, GameCommand,
    GameSwitches, GuestRating, GuestRefusal, GuestSong, GuestState, LibraryVersion, MicCommand, MicRefused, MicsNow, PhoneAudio,
    PhoneControls, PhoneMicrophones, PhoneRefused, PhoneSessionSummary, PhoneStart, Preview, QueueAdd, QueueRefused, RatingCard,
    SingerChange, SingerRefused, SongNumbers, SongWords, SongbookBackend,
};

use super::host::{PartyHost, SongLibrary};
use super::offer::Offer;
use super::phone_sounds::PhoneSounds;
use super::{OnNews, SongbookNews, controls};
use crate::{Notice, Said, lock};

/// How many songs of the queue guests see.
const SHOWN: usize = 5;

/// Answers the songbook's server from the library and the party.
pub struct Backend<H> {
    pub(super) host: Arc<H>,
    pub(super) offer: Offer,
    pub(super) sounds: Arc<PhoneSounds<H>>,
    covers: Arc<Covers>,
    on_news: OnNews,
    numbers: Mutex<Numbers>,
}

/// The numbers as the phones were last told, and how often they changed.
#[derive(Default)]
struct Numbers {
    version: LibraryVersion,
    told: Arc<AllNumbers>,
}

impl<H: PartyHost> Backend<H> {
    pub(super) fn new(host: Arc<H>, ffmpeg: Option<PathBuf>, cache: &Path, on_news: OnNews) -> Self {
        let covers = Arc::new(Covers::open(ffmpeg.clone(), cache.join("covers"), COVERS_CAP_BYTES));
        let sounds = Arc::new(PhoneSounds::new(host.clone(), ffmpeg, cache.join("previews")));
        Self { offer: Offer::new(&host.marks()), host, sounds, covers, on_news, numbers: Mutex::default() }
    }

    pub(super) fn playable(&self, song_id: &str) -> Option<Song> {
        self.offer.playable(self.host.library(), song_id)
    }

    /// Counted anew each time, so no change can be missed: both sums are kept by their books.
    fn numbers_now(&self) -> (u64, Arc<AllNumbers>) {
        let mut now = AllNumbers::new();
        for (id, plays) in self.host.history().play_counts(&self.host.library().songs()).iter() {
            now.entry(id.clone()).or_default().plays = *plays;
        }
        for (id, rating) in self.host.ratings().summaries().iter() {
            let song: &mut SongNumbers = now.entry(id.clone()).or_default();
            (song.rated, song.liked, song.accuracy) = (rating.count, rating.liked, rating.accuracy);
        }
        for id in self.host.favourites() {
            now.entry(id).or_default().favourite = true;
        }
        let mut numbers = lock(&self.numbers);
        if *numbers.told != now {
            numbers.told = Arc::new(now);
            numbers.version.changed();
        }
        (numbers.version.get(), numbers.told.clone())
    }

    /// `None` for USDB: its songs have no files.
    fn folder_of(&self, song: &Song) -> Option<PathBuf> {
        self.host.library().source_folder(&song.source_id).filter(|_| song.usdb_id.is_none())
    }

    fn guest_song(&self, song: &Song) -> GuestSong {
        GuestSong::new(song, self.host.library().source_label(&song.source_id))
    }

    /// After a restart the history knows when the evening's last song ended.
    fn idle_sec(&self) -> Option<u64> {
        if self.host.controls().playback.can_stop() {
            return None;
        }
        let history = self.host.history();
        let ended = self.host.song_ended_at().or_else(|| history.open_on_phone().and_then(|_| history.last_evening()))?;
        Some((Utc::now() - ended).num_seconds().max(0) as u64)
    }

    /// Of a song guests are offered. The disk may be slow, so it is asked away from the server's tasks.
    async fn cover_file(&self, song_id: &str) -> Option<CoverFile> {
        let song = self.playable(song_id)?;
        tokio::task::spawn_blocking(move || cover_of(&song)).await.ok().flatten()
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

fn cover_of(song: &Song) -> Option<CoverFile> {
    CoverFile::of(Path::new(song.cover_path.as_deref().filter(|path| !path.is_empty())?))
}

impl<H: PartyHost> SongbookBackend for Backend<H> {
    fn library_version(&self) -> u64 {
        self.offer.version()
    }

    fn catalog(&self) -> SongbookCatalog {
        let mut catalog = self.offer.catalog(self.host.library());
        if self.covers.is_available() {
            let songs = self.offer.songs(self.host.library());
            for entry in &mut catalog.songs {
                entry.cover = songs.find(&entry.id).and_then(cover_of).map(|cover| cover.tag().to_owned());
            }
        }
        catalog
    }

    async fn cover(&self, song_id: &str, width: CoverWidth) -> Cover<PathBuf> {
        match self.cover_file(song_id).await {
            Some(file) => self.covers.picture(file, width).await,
            None => Cover::None,
        }
    }

    async fn cover_color(&self, song_id: &str) -> Cover<String> {
        match self.cover_file(song_id).await {
            Some(file) => self.covers.color(file).await,
            None => Cover::None,
        }
    }

    async fn guest_state(&self, client_id: Option<&str>) -> GuestState {
        let songs = self.offer.songs(self.host.library());
        let (background, rating) = (self.host.background(), self.rating_card(client_id));
        let result_open = self.host.result_open();
        let idle_sec = self.idle_sec();
        let can_end = self.host.left_over() || self.host.history().open_on_phone().is_some();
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
                result_open,
                idle_sec,
                can_end,
            })
        })
    }

    async fn request(&self, song_id: &str, guest: &str, client_id: &str) -> Result<(), GuestRefusal> {
        let song = self.playable(song_id).ok_or(GuestRefusal::UnknownSong)?;
        let new = NewRequest { song_id, guest, client_id };
        self.host.change_requests(|desk, view| desk.request(new, Utc::now(), view))?;
        (self.on_news)(SongbookNews::NewRequest(Notice::info(
            Said::format("songbook.wants_to_sing", "{0} wants to sing", &[guest.into()]),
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
        self.sounds.whole_song(&song, self.folder_of(&song).as_deref()).await
    }

    fn numbers_version(&self) -> u64 {
        self.numbers_now().0
    }

    fn numbers(&self) -> AllNumbers {
        AllNumbers::clone(&self.numbers_now().1)
    }

    async fn words(&self, song_id: &str) -> SongWords {
        match self.playable(song_id) {
            Some(song) => self.sounds.words(&song).await,
            None => SongWords::None,
        }
    }

    async fn chorus_sec(&self, song_id: &str) -> Option<f64> {
        let song = self.playable(song_id)?;
        self.sounds.chorus_sec(&song, self.folder_of(&song).as_deref()).await
    }

    async fn end_evening(&self) -> Result<Option<PhoneSessionSummary>, EveningNotEnded> {
        if self.host.controls().playback.can_stop() {
            return Err(EveningNotEnded::InSong);
        }
        let ended = self.host.end_evening().map_err(|e| {
            log::error!("The evening could not be ended: {e}");
            EveningNotEnded::Failed
        })?;
        let summary = |id| self.host.history().summary_on_phone(id).ok_or(EveningNotEnded::Failed);
        ended.map(summary).transpose()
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

    async fn controls(&self) -> PhoneControls {
        controls::state(self)
    }

    async fn tonight(&self) -> Option<PhoneSessionSummary> {
        let history = self.host.history();
        history.summary_on_phone(history.open_on_phone()?.id)
    }

    fn tv_controls_visible(&self) -> Option<bool> {
        self.host.tv_controls_visible()
    }

    async fn make(&self, request: uk_songbook::making::Make) -> Result<uk_songbook::making::Made, uk_songbook::making::Refused> {
        self.host.make(request).await
    }

    async fn mic_check(
        &self,
        request: uk_songbook::room::MicCheck,
    ) -> Result<uk_songbook::room::CheckReply, uk_songbook::room::Refused> {
        self.host.mic_check(request).await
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

    fn phone_mics(&self) -> Option<Arc<dyn PhoneMicrophones>> {
        self.host.phone_mics()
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

    async fn game_command(&self, command: GameCommand) -> Result<(), PhoneRefused> {
        self.host.run(controls::settle(self, command)?).await
    }

    /// Only songs guests are offered.
    async fn add_to_queue(&self, add: QueueAdd) -> Result<String, QueueRefused> {
        let song = self.playable(&add.song_id).ok_or(QueueRefused::UnknownSong)?;
        self.host.add_to_queue(song, add)
    }

    async fn remove_from_queue(&self, id: &str) -> bool {
        self.host.remove_from_queue(id.to_owned()).await
    }

    async fn start(&self) -> Option<PhoneStart> {
        self.host.start()
    }

    async fn name_queued(&self, id: &str, singers: Vec<NextSinger>) -> Result<(), QueueRefused> {
        self.host.name_queued(id, singers)
    }
}
