use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use uk_core::game::{Difficulty, LyricsHiding};
use uk_core::localization::Said;
use uk_core::playback::PlaybackState;
use uk_core::players::{EveningSingers, MicCheck, MicMark, MicNow, NextSinger, PlayerConfig, Who, plan_mics};
use uk_core::queue::Playlist;
use uk_core::songbook::{NewRequest, QueueView, SongbookCatalog};
use uk_core::songs::Song;
use uk_songbook::making::{Failure, Job, Made, Make, Reason, Refused, Step, Video};
use uk_songbook::{
    AllNumbers, BackgroundAction, Cover, CoverWidth, EveningNotEnded, GameCommand, GameSwitches, GuestRating, GuestRefusal,
    GuestSong, GuestState, LibraryVersion, MicCommand, MicRefused, MicsNow, OnStageSong, PhoneAudio, PhoneControls, PhoneLane,
    PhoneMicrophones, PhoneNamed, PhoneRefused, PhoneSession, PhoneSessionSinger, PhoneSessionSong, PhoneSessionSummary,
    PhoneSingerScore, PhoneSlot, PhoneStart, PhoneTime, Preview, QueueAdd, QueueRefused, QueueSong, RatingCard, RequestDesk,
    SingerChange, SingerRefused, SongWords, SongbookBackend, WordsLine,
};

/// How long a song takes in an app where they are [sung through](Party::sung_through).
const SONG_TAKES: Duration = Duration::from_secs(4);
const COUNTDOWN: Duration = Duration::from_secs(3);
/// "abba" has a cover that cannot be read, "queen" and "duet" have one, "toto" has none.
const COVER_TAGS: [(&str, &str); 3] = [("queen", "9f2c01ab"), ("duet", "0a1b2c3d"), ("abba", "00000bad")];

pub type Rated = (String, String, Option<i32>, Option<i32>);

/// An app with a library, a queue and requests, that plays nothing.
pub struct FakeApp {
    pub songs: Vec<Song>,
    pub version: LibraryVersion,
    pub party: Mutex<Party>,
    /// Of every song.
    pub audio: Mutex<PhoneAudio>,
    pub previews: Mutex<HashMap<String, Preview>>,
    /// Song, phone, and the stars for both questions.
    pub rated: Mutex<Vec<Rated>>,
    pub catalogs_built: AtomicUsize,
    /// What the phones that are microphones send.
    pub phones: Arc<FakePhones>,
}

/// Phones as microphones: what they send is counted, and a test says what they are told. A phone that sent is a microphone
/// in the place after the set-up microphones.
#[derive(Default)]
pub struct FakePhones(pub Mutex<Phones>);

#[derive(Default)]
pub struct Phones {
    /// The phones that are microphones, in the order they came.
    pub there: Vec<String>,
    /// Messages and blocks of 20 ms of all of them.
    pub messages: usize,
    pub blocks: usize,
    /// The flags of the state record: 1 listen, 2 in song, 4 heard, 8 weak.
    pub flags: u8,
    /// Every place is taken.
    pub full: bool,
    pub stopped: Vec<String>,
}

impl PhoneMicrophones for FakePhones {
    fn take(&self, phone: &str, _rate: f64, mut bytes: &[u8]) -> Option<Vec<u8>> {
        let mut phones = self.0.lock().unwrap();
        if !phones.there.iter().any(|one| one == phone) {
            phones.there.push(phone.to_owned());
        }
        phones.messages += 1;
        let mut answer = vec![];
        while let Some(kind) = bytes.first() {
            let length = match *kind {
                1 => {
                    phones.blocks += 1;
                    24 + usize::from(u16::from_le_bytes(bytes.get(2..4)?.try_into().ok()?)) * 2
                }
                2 => 32,
                3 => {
                    answer.extend([3, 0, 0, 0, 0, 0, 0, 0]);
                    answer.extend(bytes.get(8..16)?);
                    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?;
                    answer.extend((now.as_secs_f64() * 1e3).to_le_bytes());
                    16
                }
                5 => 8,
                _ => return None,
            };
            bytes = bytes.get(length..)?;
        }
        answer.extend([4, phones.flags, 0, 0, 0, 0, 0, 0]);
        Some(answer)
    }

    fn state(&self, _phone: &str) -> Option<Vec<u8>> {
        Some(vec![4, self.0.lock().unwrap().flags, 0, 0, 0, 0, 0, 0])
    }

    fn stop(&self, phone: &str) {
        let mut phones = self.0.lock().unwrap();
        phones.there.retain(|one| one != phone);
        phones.stopped.push(phone.to_owned());
    }

    fn is_full(&self, _phone: &str) -> bool {
        self.0.lock().unwrap().full
    }
}

fn why(code: &str) -> Failure {
    let reason: Reason = serde_json::from_value(code.into()).unwrap();
    Failure::new(reason, (reason == Reason::Other).then(|| "Demucs failed: out of memory".into()))
}

#[derive(Default)]
pub struct Party {
    pub queue: Playlist,
    /// How loud each microphone is in the speakers, where a phone set it.
    pub mix: HashMap<i32, f64>,
    pub settings: Vec<uk_songbook::room::Section>,
    pub tv_settings: bool,
    pub simulate_tv: bool,
    pub auto_solos: bool,
    pub start_after_plan: bool,
    pub auto_started: usize,
    /// Deterministic countdown for one observation, then playing.
    pub countdown: bool,
    /// Play counts down for three seconds too, as "Sing now" does: it can be taken back.
    pub counts_down: bool,
    pub starts: usize,
    /// The start that counts down.
    pub start: Option<(String, Instant)>,
    pub taken_back: Option<String>,
    pub paused: bool,
    /// A phone skipped to the words.
    pub intro_skipped: bool,
    /// How long ago the last song ended, as a test sets it.
    pub idle_sec: Option<u64>,
    pub ended_at: Option<Instant>,
    /// The desktop during S3. Queue ids differ from song ids, loading removes the entry,
    /// and Room and Workshop still answer Later.
    pub live_check: bool,
    pub queued_ids: HashMap<String, String>,
    pub job: Option<(Job, String, bool)>,
    pub desk: RequestDesk,
    pub loaded: Option<String>,
    pub commands: Vec<GameCommand>,
    pub background: Vec<BackgroundAction>,
    /// The answer to the next commands.
    pub refuses: Option<String>,
    /// Why no song loads: the text as the TV says it, with its key.
    pub cannot_load: Option<Vec<Said>>,
    pub singers: EveningSingers,
    /// What phones added to the queue, with the singers as checked.
    pub added: Vec<(String, Vec<NextSinger>, bool)>,
    /// Set up as [`mics`]: 1–3 connected and switched on, 4 off; nobody holds one.
    pub mics: MicsNow,
    /// Who sings the song that runs, or that is over and still on the stage.
    pub sung: Option<MicCheck>,
    /// The song on the stage is over. As in the app it stays there until another one is loaded, and the plan stays its own.
    pub is_over: bool,
    /// The clock of who put a microphone down when.
    pub clock: u64,
    pub switches: GameSwitches,
    /// As the controls set them; `None`: 1× and every other word.
    pub speed: Option<f64>,
    pub hiding: Option<LyricsHiding>,
    /// Loaded from the queue; the duet has its music and its singer apart, the others one track.
    pub on_stage: Option<String>,
    /// Tonight's session as a test sets it; `None`: the sample session.
    pub tonight: Option<PhoneSessionSummary>,
    /// Open for rating: "abba", until another song was sung.
    pub rating: Option<RatingCard>,
    /// Songs play for a moment, then their result is on the TV and they may be rated. "toto" has no sound and no words.
    pub sung_through: bool,
    pub started_at: Option<Instant>,
    pub result_open: bool,
    pub evening_over: bool,
    pub background_off: bool,
    pub background_skips: usize,
    pub numbers: AllNumbers,
    pub numbers_version: u64,
}

impl Party {
    fn start_planned(&mut self, automatic: bool) {
        let check = self.mics.next.take().expect("cannot start twice");
        let sung: Vec<_> = check.plan.takes.iter().filter(|t| t.mic.is_some()).map(|t| t.singer.clone()).collect();
        self.singers.remember_sung(&sung);
        self.sings(check);
        if automatic {
            self.auto_started += 1;
            self.countdown = true;
        }
        // As in the app: it leaves the queue at the countdown
        if let Some(id) = &self.on_stage {
            self.queue.remove(id);
        }
    }

    /// The song on the stage begins: its singers hold their microphones.
    fn sings(&mut self, check: MicCheck) {
        for take in &check.plan.takes {
            if let Some(mic) = take.mic {
                self.clock += 1;
                self.mics.now = uk_core::players::take(&self.mics.now, mic, take.singer.who.clone(), self.clock);
            }
        }
        self.mics.singing = check.plan.takes.iter().filter_map(|take| take.mic).collect();
        (self.sung, self.mics.next, self.is_over) = (Some(check), None, false);
    }

    /// Who sings an entry, over the microphones as they are now; `None`: nobody was named.
    fn plan_for(&self, id: &str) -> Option<MicCheck> {
        let (_, people, _) = self.added.iter().rev().find(|(added, ..)| added == id)?;
        Some(MicCheck::new(plan_mics(people, &self.mics.now)))
    }

    /// The app plans the song on its stage, also when it is over; with nothing there the first of the queue.
    fn planned_entry(&self) -> Option<String> {
        self.on_stage.clone().or_else(|| self.queue.items().first().map(|song| song.id.clone()))
    }

    /// Each microphone, and who sings into it: an unnamed voice in a song only if it was heard.
    /// `phones`: so many have a place after the set-up microphones.
    fn lanes(&self, is_duet: bool, phones: usize) -> Vec<PhoneLane> {
        let plan = self.sung.as_ref().filter(|_| self.is_singing() || self.is_over).or(self.mics.next.as_ref());
        let takes = plan.map(|check| check.plan.takes.as_slice()).unwrap_or_default();
        let lane = |player: &PlayerConfig| {
            let take = takes.iter().find(|take| take.mic == Some(player.id));
            let singer = take.and_then(|take| match &take.singer.who {
                Who::Name(name) => Some(name.clone()),
                Who::Voice(_) => None,
            });
            let is_before = !self.is_singing() && !self.is_over;
            PhoneLane {
                id: player.id,
                name: player.mic_label(),
                selected: take.is_some_and(|take| is_before || take.heard || singer.is_some()),
                singer,
                mix_gain: self.mix.get(&player.id).copied().unwrap_or(0.5),
                voice: is_duet.then(|| take.and_then(|take| take.singer.voice).map_or(-2, |voice| voice as i32)),
            }
        };
        with_phones(&self.mics.players, phones).iter().map(lane).collect()
    }

    /// The song of an entry of the queue; without entries of their own the two have the same id.
    fn song_of<'a>(&'a self, id: &'a str) -> &'a str {
        self.queued_ids.get(id).map_or(id, String::as_str)
    }

    fn is_singing(&self) -> bool {
        !self.mics.singing.is_empty()
    }

    /// Three seconds later nothing can be taken back.
    fn counting(&self) -> Option<PhoneStart> {
        let (id, since) = self.start.as_ref()?;
        let left = COUNTDOWN.checked_sub(since.elapsed()).filter(|left| !left.is_zero())?;
        Some(PhoneStart { id: id.clone(), cancel_ms: left.as_millis() as u32 })
    }

    fn count_down(&mut self) {
        self.starts += 1;
        self.start = Some((self.starts.to_string(), Instant::now()));
        self.paused = false;
        if self.sung_through {
            self.started_at = Some(Instant::now());
            self.rating = None;
        }
    }

    fn move_before(&mut self, id: &str, before: Option<&str>) {
        let song = self.queue.items().iter().find(|song| song.id == id).cloned();
        let Some(song) = song.filter(|_| before != Some(id)) else { return };
        self.queue.remove(id);
        self.queue.add(song);
        while let Some(before) = before
            && let Some(at) = self.queue.items().iter().position(|song| song.id == id)
            && self.queue.items()[..at].iter().any(|song| song.id == before)
        {
            self.queue.move_up(id);
        }
    }

    fn sing_now(&mut self, id: &str) -> Result<(), PhoneRefused> {
        if self.is_singing() {
            return Err(PhoneRefused::coded("in_song", "A song is running."));
        }
        if !self.queue.remove(id) {
            return Err(PhoneRefused::new("transport.gone", "This song is no longer available"));
        }
        let plan = self.plan_for(id).unwrap_or_else(|| MicCheck::new(plan_mics(&[], &self.mics.now)));
        self.sings(plan);
        if self.mics.singing.is_empty() {
            self.mics.singing.push(1);
        }
        (self.on_stage, self.result_open) = (Some(id.to_owned()), false);
        self.count_down();
        Ok(())
    }

    /// `song`: the one on the stage.
    fn cancel_start(&mut self, start: &str, song: Option<Song>) -> Result<(), PhoneRefused> {
        if self.taken_back.as_deref() == Some(start) {
            return Ok(());
        }
        let song = song.filter(|_| self.counting().is_some_and(|now| now.id == start));
        let song = song.ok_or_else(|| PhoneRefused::coded("too_late", "The song has started already."))?;
        (self.start, self.started_at, self.taken_back) = (None, None, Some(start.to_owned()));
        self.mics.singing.clear();
        let id = song.id.clone();
        if !self.queue.items().iter().any(|queued| queued.id == id) {
            self.queue.add(song);
        }
        let first = self.queue.items()[0].id.clone();
        self.move_before(&id, Some(&first));
        let people = self.added.iter().rev().find(|(added, ..)| *added == id).map(|(_, people, _)| people.clone());
        let plan = plan_mics(&people.unwrap_or_default(), &self.mics.now);
        self.mics.next = Some(MicCheck::new(plan));
        Ok(())
    }

    fn checked(&self, sent: Vec<PhoneNamed>, is_duet: bool) -> Result<Vec<NextSinger>, QueueRefused> {
        let singers: Vec<_> = sent.into_iter().filter_map(PhoneNamed::singer).collect();
        uk_songbook::checked(&singers, is_duet, &self.singers, &self.mics.players)
    }

    fn left_over(&self) -> bool {
        !self.singers.is_empty() || self.mics.now.iter().any(|mic| mic.holder.is_some()) || !self.queue.items().is_empty()
    }

    fn end_evening(&mut self) {
        self.evening_over = true;
        (self.idle_sec, self.ended_at) = (None, None);
        self.singers = EveningSingers::default();
        self.mics.now.iter_mut().for_each(|mic| mic.holder = None);
        self.mics.next = None;
        self.desk.end_evening();
        self.queue.clear();
        self.added.clear();
        self.on_stage = None;
        (self.result_open, self.is_over) = (false, false);
        self.rating = None;
    }

    /// The song that began a moment ago is over by now.
    fn time_passes(&mut self) {
        if self.started_at.is_some_and(|at| at.elapsed() >= SONG_TAKES) {
            (self.started_at, self.start, self.ended_at) = (None, None, Some(Instant::now()));
            self.mics.singing.clear();
            self.result_open = true;
            // The first song after the end opens the next evening
            self.evening_over = false;
            let entry = self.on_stage.clone().unwrap();
            (self.is_over, self.mics.next) = (true, self.plan_for(&entry));
            let id = self.song_of(&entry).to_owned();
            self.numbers.entry(id.clone()).or_default().plays += 1;
            self.numbers_version += 1;
            self.rating = Some(RatingCard { round: self.numbers_version.to_string(), song_id: id, liked: None, ..card() });
        }
    }

    pub fn new() -> Self {
        let now = (1..=4).map(|mic| MicNow { mic, usable: mic <= 3, holder: None, idle_since: 0, phone: false }).collect();
        Self { mics: MicsNow { players: mics(), now, ..MicsNow::default() }, rating: Some(card()), ..Self::default() }
    }

    /// Microphones with these numbers were added to the first four; all are connected.
    pub fn add_mics(&mut self, added: &[i32]) {
        self.mics.players.extend(added.iter().map(|id| PlayerConfig::new(*id)));
        self.mics.players[1].mic_name = Some("Fioletowy z długim kablem".to_owned());
        let now = |player: &PlayerConfig| MicNow { mic: player.id, usable: true, holder: None, idle_since: 0, phone: false };
        self.mics.now = self.mics.players.iter().map(now).collect();
    }
}

/// Microphone 1 is called "Red, taped" and is red with stripes, 2 is plain red; the others have no name, 3 is dotted, 4 a
/// ring.
pub fn mics() -> Vec<PlayerConfig> {
    let mut mics: Vec<PlayerConfig> = (1..=4).map(PlayerConfig::new).collect();
    mics[0].mic_name = Some("Red, taped".to_owned());
    (mics[0].color, mics[0].mark) = ("red".to_owned(), MicMark::Striped);
    mics[1].color = "red".to_owned();
    mics[2].mark = MicMark::Dotted;
    mics[3].mark = MicMark::Ring;
    mics
}

impl Party {
    /// Runs `with` on the queue as the desk sees it.
    pub fn viewed<T>(&mut self, with: impl FnOnce(&mut RequestDesk, QueueView) -> T) -> T {
        let ids: Vec<&str> = self.queue.items().iter().map(|s| s.id.as_str()).collect();
        let view = QueueView { queue: &ids, active_index: self.queue.active_index(), loaded_song_id: self.loaded.as_deref() };
        with(&mut self.desk, view)
    }
}

fn named(singers: &[NextSinger]) -> Vec<PhoneNamed> {
    singers.iter().map(PhoneNamed::from).collect()
}

pub fn song(id: &str, artist: &str, title: &str) -> Song {
    Song { id: id.to_owned(), artist: artist.to_owned(), title: title.to_owned(), ..Song::default() }
}

impl FakeApp {
    pub fn new() -> Self {
        let mut queen = song("queen", "Queen", "Don't Stop Me Now");
        queen.year = Some(1978);
        queen.language = Some("English".to_owned());
        queen.genre = Some("Rock, Pop".to_owned());
        let mut duet = song("duet", "Łona & Webber", "Nie pytaj nas <b>\"'&");
        duet.is_duet = true;
        duet.voice1 = Some("Freddie Mercury".into());
        duet.voice2 = Some("David Bowie, the lower voice with a long description <b>&".into());
        duet.usdb_id = Some(7);
        (duet.year, duet.language, duet.genre) = (Some(2003), Some("Polish, English".into()), Some("Hip-Hop".into()));
        let mut abba = song("abba", "ABBA", "Waterloo");
        (abba.year, abba.language, abba.genre) = (Some(1974), Some("english; Swedish".into()), Some("pop".into()));
        Self {
            songs: vec![queen, duet, abba, song("toto", "Toto", "Africa")],
            version: LibraryVersion::new(),
            party: Mutex::new(Party::new()),
            audio: Mutex::new(PhoneAudio::None),
            previews: Mutex::default(),
            rated: Mutex::default(),
            phones: Arc::default(),
            catalogs_built: AtomicUsize::new(0),
        }
    }

    pub fn find(&self, id: &str) -> Option<Song> {
        // The one a phone had made is in the library by the time it is queued
        let made = || (id == "made").then(|| song("made", "Fixture", "Home Song"));
        self.songs.iter().find(|s| s.id == id).cloned().or_else(made)
    }

    pub fn commands(&self) -> Vec<GameCommand> {
        self.party.lock().unwrap().commands.clone()
    }
}

pub fn now() -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000, 0).unwrap()
}

impl SongbookBackend for FakeApp {
    fn library_version(&self) -> u64 {
        self.version.get()
    }

    fn catalog(&self) -> SongbookCatalog {
        self.catalogs_built.fetch_add(1, Ordering::Relaxed);
        let mut catalog = SongbookCatalog::build(&self.songs, &Default::default());
        for song in &mut catalog.songs {
            song.cover = COVER_TAGS.iter().find(|(id, _)| *id == song.id).map(|(_, tag)| (*tag).to_owned());
        }
        catalog
    }

    async fn cover(&self, song_id: &str, _: CoverWidth) -> Cover<PathBuf> {
        let picture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/songbook/picture.jpg");
        cover(song_id, picture)
    }

    async fn cover_color(&self, song_id: &str) -> Cover<String> {
        cover(song_id, "#7a2b3c".to_owned())
    }

    async fn guest_state(&self, client_id: Option<&str>) -> GuestState {
        let mut party = self.party.lock().unwrap();
        let queue = party.queue.items().iter().map(|s| GuestSong::new(s, "My songs")).collect();
        party.time_passes();
        let singing = party.on_stage.as_deref().filter(|_| !party.mics.singing.is_empty());
        let now_playing = party
            .loaded
            .as_deref()
            .or(singing)
            .and_then(|id| self.find(party.song_of(id)))
            .map(|s| GuestSong::new(&s, "My songs"));
        let rating = party.rating.clone().map(|card| match self.find(&card.song_id) {
            Some(Song { title, artist, .. }) => RatingCard { title, artist, ..card },
            None => card,
        });
        let since = party.ended_at.map(|at| at.elapsed().as_secs());
        let idle_sec = party.idle_sec.or(since).filter(|_| !party.is_singing());
        let can_end = party.left_over() || !party.evening_over;
        let (background_enabled, result_open) = (!party.background_off, party.result_open);
        let track = ["Chill – Waves", "Rain – Drops"][party.background_skips % 2];
        party.viewed(|desk, view| GuestState {
            now_playing,
            queue,
            song_count: self.songs.len(),
            mine: client_id.map(|id| desk.mine(id, view, |song| self.find(song))).unwrap_or_default(),
            taken: desk.taken(view),
            rating,
            background_track: background_enabled.then(|| track.to_owned()),
            background_enabled,
            result_open,
            idle_sec,
            can_end,
        })
    }

    async fn request(&self, song_id: &str, guest: &str, client_id: &str) -> Result<(), GuestRefusal> {
        self.find(song_id).ok_or(GuestRefusal::UnknownSong)?;
        let mut party = self.party.lock().unwrap();
        party.viewed(|desk, view| desk.request(NewRequest { song_id, guest, client_id }, now(), view))?;
        Ok(())
    }

    async fn cancel(&self, request_id: &str, client_id: &str) -> bool {
        self.party.lock().unwrap().desk.cancel(request_id, client_id)
    }

    async fn preview(&self, song_id: &str) -> Preview {
        self.previews.lock().unwrap().get(song_id).cloned().unwrap_or(Preview::None)
    }

    fn numbers_version(&self) -> u64 {
        self.party.lock().unwrap().numbers_version
    }

    fn numbers(&self) -> AllNumbers {
        self.party.lock().unwrap().numbers.clone()
    }

    async fn words(&self, song_id: &str) -> SongWords {
        let line = |text: &str, voice| WordsLine { text: text.to_owned(), voice };
        match self.find(song_id) {
            Some(song) if song.is_duet => SongWords::Lines(vec![
                line("I ask you this", Some(0)),
                line("And I ask you that", Some(1)),
                line("Do not ask us", None),
            ]),
            Some(song) if song.id != "toto" => {
                SongWords::Lines((1..=40).map(|i| line(&format!("Line {i} of {}", song.title), Some(0))).collect())
            }
            _ => SongWords::None,
        }
    }

    async fn chorus_sec(&self, _song_id: &str) -> Option<f64> {
        Some(20.0)
    }

    async fn end_evening(&self) -> Result<Option<PhoneSessionSummary>, EveningNotEnded> {
        {
            let party = self.party.lock().unwrap();
            if !party.mics.singing.is_empty() {
                return Err(EveningNotEnded::InSong);
            }
        }
        let summary = self.tonight().await;
        self.party.lock().unwrap().end_evening();
        Ok(summary)
    }

    async fn phone_audio(&self, song_id: &str) -> PhoneAudio {
        if song_id == "toto" && self.party.lock().unwrap().sung_through {
            return PhoneAudio::None;
        }
        self.audio.lock().unwrap().clone()
    }

    async fn rate(&self, song_id: &str, client_id: &str, liked: Option<i32>, accuracy: Option<i32>) -> bool {
        let party = &mut *self.party.lock().unwrap();
        let open = party.rating.as_mut().filter(|card| card.song_id == song_id);
        let is_open = open.is_some();
        if let Some(card) = open {
            (card.liked, card.accuracy) = (liked.or(card.liked), accuracy.or(card.accuracy));
            let numbers = party.numbers.entry(song_id.to_owned()).or_default();
            (numbers.rated, numbers.liked, numbers.accuracy) = (1, card.liked.map(f64::from), card.accuracy.map(f64::from));
            party.numbers_version += 1;
            self.rated.lock().unwrap().push((song_id.to_owned(), client_id.to_owned(), liked, accuracy));
        }
        is_open
    }

    async fn rating(&self, song_id: &str) -> GuestRating {
        if song_id == "abba" { GuestRating { count: 3, liked: Some(4.25) } } else { GuestRating::default() }
    }

    async fn change_background(&self, action: BackgroundAction) {
        let mut party = self.party.lock().unwrap();
        match action {
            BackgroundAction::Enable => party.background_off = false,
            BackgroundAction::Disable => party.background_off = true,
            BackgroundAction::Skip => party.background_skips += 1,
        }
        party.background.push(action);
    }

    fn tv_controls_visible(&self) -> Option<bool> {
        let party = self.party.lock().unwrap();
        (party.simulate_tv && !party.live_check).then_some(party.mics.singing.is_empty())
    }

    async fn controls(&self) -> PhoneControls {
        let mut party = self.party.lock().unwrap();
        party.time_passes();
        let counting = std::mem::take(&mut party.countdown);
        let row = |id: &str, song: &Song| QueueSong {
            id: id.to_owned(),
            title: song.title.clone(),
            artist: song.artist.clone(),
            available: true,
            ..QueueSong::default()
        };
        let on_stage = party
            .on_stage
            .as_deref()
            .and_then(|id| party.queue.items().iter().find(|row| row.id == id).cloned().or_else(|| self.find(party.song_of(id))));
        PhoneControls {
            voice_names: std::array::from_fn(|i| on_stage.as_ref()?.voice_name(i).map(str::to_owned)),
            is_duet: on_stage.as_ref().is_some_and(|s| s.is_duet),
            title: on_stage.as_ref().map(|song| song.title.clone()),
            artist: on_stage.as_ref().map(|song| song.artist.clone()),
            on_stage: party
                .on_stage
                .as_ref()
                .map(|id| OnStageSong { song_id: party.song_of(id).to_owned(), entry_id: id.clone() }),
            can_pause: party.simulate_tv && party.is_singing() && !party.paused && party.counting().is_none(),
            can_resume: party.simulate_tv && party.is_singing() && party.paused,
            can_play: party.simulate_tv && on_stage.is_some() && party.mics.singing.is_empty(),
            can_load: party.simulate_tv && party.mics.singing.is_empty(),
            has_track_mix: on_stage
                .as_ref()
                .is_some_and(|song| if party.live_check { song.has_instrumental() } else { song.is_duet }),
            vocals_gain: 0.35,
            instrumental_gain: 0.8,
            playback: if party.counting().is_some() {
                PlaybackState::Countdown
            } else if party.simulate_tv && party.paused && party.is_singing() {
                PlaybackState::Paused
            } else if counting || !party.simulate_tv {
                PlaybackState::Countdown
            } else if !party.mics.singing.is_empty() {
                PlaybackState::Playing
            } else if party.is_over {
                PlaybackState::Score
            } else if on_stage.is_some() {
                PlaybackState::Loaded
            } else {
                PlaybackState::Idle
            },
            lyrics_hiding: party.hiding.unwrap_or(LyricsHiding::EveryOtherWord),
            time: Some(PhoneTime {
                position_sec: 12.5,
                start_sec: 0.0,
                end_sec: 200.0,
                playing: !party.paused,
                can_skip_to_lyrics: !party.intro_skipped,
            }),
            speed: party.speed.unwrap_or(1.0),
            queue: party
                .queue
                .items()
                .iter()
                .map(|s| QueueSong { song_id: Some(party.song_of(&s.id).to_owned()), ..row(&s.id, s) })
                .collect(),
            players: party.lanes(on_stage.as_ref().is_some_and(|song| song.is_duet), self.phones.0.lock().unwrap().there.len()),
            ..PhoneControls::default()
        }
    }

    async fn game_command(&self, command: GameCommand) -> Result<(), PhoneRefused> {
        let mut party = self.party.lock().unwrap();
        if let Some(reason) = party.refuses.clone() {
            return Err(PhoneRefused::said(reason));
        }
        let loads = matches!(
            command,
            GameCommand::SingNow { .. }
                | GameCommand::Load { .. }
                | GameCommand::LoadQueued { .. }
                | GameCommand::LoadNext { .. }
        );
        if let Some(why) = party.cannot_load.clone().filter(|_| loads) {
            return Err(PhoneRefused::not_loaded(why));
        }

        let command = match command {
            GameCommand::LoadNext { confirm_blacklisted } if party.sung_through => {
                let song_id = party.queue.items().first().ok_or_else(|| PhoneRefused::said("empty".to_owned()))?.id.clone();
                GameCommand::LoadQueued { song_id, confirm_blacklisted }
            }
            other => other,
        };

        let queued = |party: &Party, id: &str| party.queue.items().iter().any(|song| song.id == id);
        let gone = || PhoneRefused::new("transport.gone", "This song is no longer available");
        match &command {
            GameCommand::SingNow { song_id, .. } => party.sing_now(song_id)?,
            GameCommand::CancelStart { start_id } => {
                let song = party.on_stage.clone().and_then(|id| {
                    let song = self.find(party.song_of(&id))?;
                    Some(Song { id, ..song })
                });
                party.cancel_start(start_id, song)?;
            }
            GameCommand::MoveNext { song_id } => {
                queued(&party, song_id).then_some(()).ok_or_else(gone)?;
                let first = party.queue.items()[0].id.clone();
                party.move_before(song_id, Some(&first));
            }
            GameCommand::MoveTo { song_id, before } => {
                let both = queued(&party, song_id) && before.as_ref().is_none_or(|before| queued(&party, before));
                both.then_some(()).ok_or_else(gone)?;
                party.move_before(song_id, before.as_deref());
            }
            GameCommand::Pause => party.paused = true,
            GameCommand::Resume => party.paused = false,
            GameCommand::CloseResult => party.result_open = false,
            GameCommand::RemoveFromQueue { song_id } => _ = party.queue.remove(song_id),
            GameCommand::MoveUp { song_id } => party.queue.move_up(song_id),
            GameCommand::MoveDown { song_id } => party.queue.move_down(song_id),
            GameCommand::SetSpeed(speed) => party.speed = Some(*speed),
            GameCommand::Load { song_id } if party.live_check => {
                party.is_over = false;
                party.on_stage = Some(song_id.clone());
                let people = [NextSinger { who: uk_core::players::Who::Voice(1), voice: None }];
                party.mics.next = Some(MicCheck::new(plan_mics(&people, &party.mics.now)));
            }
            GameCommand::LoadQueued { song_id, .. } => {
                (party.result_open, party.is_over) = (false, false);
                party.on_stage = Some(song_id.clone());
                if party.live_check {
                    party.on_stage = party.queued_ids.get(song_id).cloned();
                    party.queue.remove(song_id);
                }
                if party.simulate_tv {
                    let chart = party.on_stage.as_deref().and_then(|id| self.find(id));
                    party.mics.voice_names = std::array::from_fn(|i| chart.as_ref()?.voice_name(i).map(str::to_owned));
                    let (_, people, _) = party.added.iter().rev().find(|(id, _, _)| id == song_id).unwrap();
                    let plan = plan_mics(people, &party.mics.now);
                    let auto = party.auto_solos && people.len() == 1;
                    party.mics.next = Some(MicCheck::new(plan));
                    if auto {
                        party.start_planned(true)
                    }
                }
            }
            GameCommand::Play if party.simulate_tv => {
                party.start_planned(false);
                if party.counts_down {
                    party.count_down();
                }
                if party.sung_through {
                    party.started_at = Some(Instant::now());
                    party.rating = None;
                }
            }

            GameCommand::SetLyricsHiding(hiding) => party.hiding = Some(*hiding),
            GameCommand::SkipToLyrics if party.simulate_tv => party.intro_skipped = true,
            GameCommand::SkipSong if party.simulate_tv => {
                party.intro_skipped = false;
                party.mics.singing.clear();
                party.is_over = false;
                if let Some(id) = party.on_stage.take() {
                    party.queue.remove(&id);
                }
            }
            GameCommand::HideNotes(on) => party.switches.notes_hidden = *on,
            GameCommand::HidePoints(on) => party.switches.points_hidden = *on,
            GameCommand::Keep(on) => party.switches.keep = *on,
            GameCommand::SetVolume(volume) => party.switches.volume = *volume,
            GameCommand::SetMicGain { player_id, gain } => _ = party.mix.insert(*player_id, *gain),
            _ => {}
        }
        party.commands.push(command);
        Ok(())
    }

    async fn queue_singers(&self) -> HashMap<String, Vec<NextSinger>> {
        let party = self.party.lock().unwrap();
        party.added.iter().map(|(id, singers, _)| (id.clone(), singers.clone())).collect()
    }

    async fn game_switches(&self) -> GameSwitches {
        self.party.lock().unwrap().switches
    }

    async fn tonight(&self) -> Option<PhoneSessionSummary> {
        let (set, over) = {
            let party = self.party.lock().unwrap();
            (party.tonight.clone(), party.evening_over)
        };
        if over {
            return None;
        }
        if set.is_some() {
            return set;
        }
        let score = || PhoneSingerScore { voice: 0, player_id: 1, name: Some("Anna".to_owned()), share: Some(0.75), score: 7500 };
        Some(PhoneSessionSummary {
            session: session(),
            songs: vec![PhoneSessionSong {
                song_id: "abba".into(),
                title: "Waterloo".to_owned(),
                artist: "ABBA".to_owned(),
                started_at: "2026-12-17T20:05:00Z".to_owned(),
                finished: true,
                counted: true,
                sung_sec: 160.0,
                speed: 1.0,
                singers: vec![score()],
            }],
            best: Some(score()),
            best_title: Some("Waterloo".to_owned()),
            best_artist: Some("ABBA".to_owned()),
            singers: vec![PhoneSessionSinger {
                player_id: 1,
                name: Some("Anna".to_owned()),
                songs: 1,
                average: Some(0.75),
                best: Some(0.75),
            }],
        })
    }

    async fn make(&self, request: Make) -> Result<Made, Refused> {
        let mut party = self.party.lock().unwrap();
        if party.live_check {
            return Err(Refused::Later);
        }
        let stop = matches!(request, Make::Stop { .. });
        match request {
            // "why bot" finds a video that fails for this reason, "why waiting" one that waits
            Make::Search { query } if query.starts_with("why search ") => Err(why(&query[11..]).into()),
            Make::Search { query } if query.starts_with("why ") => {
                Ok(Made::Videos(vec![Video { source: query, title: "Home Song".into(), duration_sec: 210 }]))
            }
            Make::Search { .. } => {
                Ok(Made::Videos(vec![Video { source: "fixture".into(), title: "Home Song".into(), duration_sec: 210 }]))
            }
            Make::Start { source, client, words, singers } => {
                let reason = source.strip_prefix("why ");
                if source != "fixture" && reason.is_none() {
                    return Err(Refused::Gone);
                }
                let name = party.singers.of_phone_own(&client).ok_or(Refused::Gone)?.name.clone();
                let singers = if singers.is_empty() {
                    uk_songbook::everybody(Some(&name), false, &party.singers, &party.mics)
                } else {
                    party.checked(singers, false).map_err(Refused::Singers)?
                };
                let mut job = Job {
                    id: "one".into(),
                    title: "Home Song".into(),
                    step: Step::Notes,
                    remaining_sec: Some(180),
                    wait_sec: None,
                    failure: None,
                    singers: named(&singers),
                };
                match reason {
                    None => {}
                    Some("waiting") => (job.step, job.wait_sec) = (Step::Waiting, Some(900)),
                    Some(code) => (job.step, job.failure) = (Step::Failed, Some(why(code))),
                }
                party.job = Some((job.clone(), name, words.is_none()));
                Ok(Made::Job(job))
            }
            Make::Singers { id, singers } => {
                party.job.as_ref().filter(|(j, ..)| j.id == id).ok_or(Refused::Gone)?;
                let singers = party.checked(singers, false).map_err(Refused::Singers)?;
                let (job, ..) = party.job.as_mut().unwrap();
                if !matches!(job.step, Step::Queued | Step::Stopped) {
                    job.singers = named(&singers);
                }
                Ok(Made::Job(job.clone()))
            }
            Make::Retry { id, words } => {
                let (job, _, ready) = party.job.as_mut().filter(|(j, ..)| j.id == id).ok_or(Refused::Gone)?;
                (job.step, job.failure, *ready) = (Step::Notes, None, words.is_none());
                Ok(Made::Job(job.clone()))
            }
            Make::Status { id } | Make::Stop { id } => {
                let (job, _, ready) = party.job.as_mut().filter(|(j, ..)| j.id == id).ok_or(Refused::Gone)?;
                if !matches!(job.step, Step::Notes | Step::Waiting) || (job.step == Step::Waiting && !stop) || (!stop && !*ready)
                {
                    return Ok(Made::Job(job.clone()));
                }
                job.remaining_sec = None;
                job.step = if stop { Step::Stopped } else { Step::Queued };
                let job = job.clone();
                if !stop {
                    party.queue.add(song("made", "Fixture", &job.title));
                    let singers = job.singers.iter().cloned().filter_map(PhoneNamed::singer).collect();
                    party.added.push(("made".into(), singers, false));
                }
                Ok(Made::Job(job))
            }
        }
    }

    async fn room(
        &self,
        request: uk_songbook::room::Request,
    ) -> Result<Vec<uk_songbook::room::Section>, uk_songbook::room::Refused> {
        use uk_songbook::room::{Control, Page, Refused as RoomError, Request, Value};
        let mut party = self.party.lock().unwrap();
        if party.live_check {
            return Err(RoomError::Later);
        }
        if party.settings.is_empty() {
            let phones = self.phones.0.lock().unwrap().there.len();
            party.settings = room_fixture(&with_phones(&party.mics.players, phones), party.mics.players.len());
        }
        match request {
            Request::Read => {}
            Request::OpenTv => party.tv_settings = true,
            Request::Change { page, id, value } => {
                let row = party
                    .settings
                    .iter_mut()
                    .find(|s| s.page == page)
                    .and_then(|s| s.rows.iter_mut().find(|row| row.id == id))
                    .filter(|row| row.accepts(&value))
                    .ok_or(RoomError::Changed)?;
                match (&mut row.control, value) {
                    (Control::Switch { value }, Value::On(on)) => *value = on,
                    (Control::Slider { value, .. }, Value::Step(step)) => *value = step,
                    (Control::Text { value } | Control::Select { value, .. }, Value::Text(s)) => *value = s,
                    (Control::Button { .. }, Value::Press) => {}
                    _ => return Err(RoomError::Changed),
                }
                if page == Page::Microphones
                    && let Control::Text { value } = &row.control
                {
                    let name = value.clone();
                    let slot = id[0..1].parse::<usize>().unwrap();
                    if let Some(player) = party.mics.players.get_mut(slot - 1) {
                        player.mic_name = Some(name);
                    }
                }
            }
        }
        Ok(party.settings.clone())
    }

    async fn evening(&self) -> EveningSingers {
        self.party.lock().unwrap().singers.clone()
    }

    async fn change_singers(&self, change: SingerChange) -> Result<String, SingerRefused> {
        let mut party = self.party.lock().unwrap();
        let old = match &change {
            SingerChange::Join { client_id, .. } => party.singers.of_phone_own(client_id).map(|s| s.name.clone()),
            SingerChange::Rename { old, .. } => Some(old.clone()),
            _ => None,
        };
        let is_removal = matches!(change, SingerChange::Remove { .. });
        let players = party.mics.players.clone();
        let kept = change.apply(&mut party.singers, &players)?;
        if is_removal {
            let who = Who::Name(kept.clone());
            let party = &mut *party;
            party.mics.now.iter_mut().filter(|mic| mic.holder.as_ref() == Some(&who)).for_each(|mic| mic.holder = None);
            let queue = &mut party.queue;
            party.added.retain_mut(|(id, singers, _)| {
                singers.retain(|singer| !singer.who.is(&who));
                !singers.is_empty() || !queue.remove(id)
            });
        }
        if let Some(old) = old.map(Who::Name) {
            for (_, singers, _) in &mut party.added {
                for singer in singers {
                    if singer.who.is(&old) {
                        singer.who = Who::Name(kept.clone());
                    }
                }
            }
        }
        Ok(kept)
    }

    async fn start(&self) -> Option<PhoneStart> {
        self.party.lock().unwrap().counting()
    }

    async fn remove_from_queue(&self, id: &str) -> bool {
        let mut party = self.party.lock().unwrap();
        if party.is_singing() && party.on_stage.as_deref() == Some(id) {
            return false;
        }
        let waited = party.on_stage.take_if(|on| on == id).is_some();
        party.queue.remove(id) || waited
    }

    async fn add_to_queue(&self, add: QueueAdd) -> Result<String, QueueRefused> {
        let mut song = self.find(&add.song_id).ok_or(QueueRefused::UnknownSong)?;
        let mut party = self.party.lock().unwrap();
        let singers = add.checked(song.is_duet, &party.singers, &party.mics.players)?;
        if party.live_check {
            let id = (party.added.len() + 1).to_string();
            party.queued_ids.insert(id.clone(), song.id);
            song.id = id;
        }
        party.added.push((song.id.clone(), singers, add.next));
        let id = song.id.clone();
        party.queue.add(song);
        if add.next {
            let first = party.queue.items()[0].id.clone();
            party.move_before(&id, Some(&first));
        }
        Ok(id)
    }

    async fn name_queued(&self, id: &str, singers: Vec<NextSinger>) -> Result<(), QueueRefused> {
        let party = &mut *self.party.lock().unwrap();
        let sings = party.on_stage.as_deref() == Some(id) && !party.mics.singing.is_empty();
        let song = party.queue.items().iter().find(|song| song.id == id && !sings).ok_or(QueueRefused::UnknownSong)?;
        let singers = uk_songbook::checked(&singers, song.is_duet, &party.singers, &party.mics.players)?;
        match party.added.iter_mut().rev().find(|(added, ..)| added == id) {
            Some(entry) => entry.1 = singers,
            None => party.added.push((id.to_owned(), singers, false)),
        }
        Ok(())
    }

    fn phone_mics(&self) -> Option<Arc<dyn PhoneMicrophones>> {
        Some(self.phones.clone())
    }

    async fn microphones(&self) -> MicsNow {
        let mut p = self.party.lock().unwrap();
        let mut snapshot = p.mics.clone();
        let first = i32::try_from(snapshot.players.len()).unwrap() + 1;
        for (mic, phone) in (first..).zip(&self.phones.0.lock().unwrap().there) {
            if snapshot.players.iter().all(|player| player.id != mic) {
                snapshot.players.push(PlayerConfig::new(mic));
                snapshot.now.push(MicNow { mic, usable: true, holder: None, idle_since: 0, phone: false });
            }
            snapshot.phones.push(PhoneSlot { mic, phone: phone.clone(), of: None });
        }
        if let Some(entry) = p.planned_entry().filter(|_| p.simulate_tv) {
            if snapshot.next.is_none() && p.on_stage.is_none() {
                snapshot.next = p.plan_for(&entry);
            }
            snapshot.next_entry_id = entry;
        }
        if let Some(first) = p.queue.items().iter().find(|song| Some(&song.id) != p.on_stage.as_ref()).filter(|_| p.is_singing())
            && let Some((_, people, _)) = p.added.iter().rev().find(|(id, ..)| *id == first.id)
        {
            let check = MicCheck::new(plan_mics(people, &p.mics.now));
            let voice_names = std::array::from_fn(|i| first.voice_name(i).map(str::to_owned));
            snapshot.after_this = Some(uk_songbook::NextPlan { entry_id: first.id.clone(), check, voice_names });
        }
        if p.start_after_plan && p.mics.next.is_some() {
            p.start_after_plan = false;
            p.start_planned(true);
        }
        snapshot
    }

    async fn mic_command(&self, command: MicCommand) -> Result<(), MicRefused> {
        let party = &mut *self.party.lock().unwrap();
        party.clock += 1;
        let confirmed = matches!(command, MicCommand::Mine { .. });
        command.apply(&mut party.singers, &mut party.mics, party.clock)?;
        if confirmed && party.auto_solos && party.mics.next.as_ref().is_some_and(|plan| plan.may_start()) {
            party.on_stage =
                party.added.iter().rev().find(|(_, singers, next)| *next && singers.len() == 1).map(|(id, _, _)| id.clone());
            party.start_planned(true);
        }
        Ok(())
    }
}

fn cover<T>(song_id: &str, cover: T) -> Cover<T> {
    match COVER_TAGS.iter().find(|(id, _)| *id == song_id && song_id != "abba") {
        Some((_, tag)) => Cover::Ready { tag: (*tag).to_owned(), cover },
        None => Cover::None,
    }
}

fn card() -> RatingCard {
    let [song_id, title, artist] = ["abba", "Waterloo", "ABBA"].map(str::to_owned);
    RatingCard { round: "1".to_owned(), song_id, title, artist, liked: Some(4), accuracy: None }
}

fn session() -> PhoneSession {
    let started_at = "2026-12-17T20:00:00Z".to_owned();
    PhoneSession { id: 3, name: Some("Birthday".to_owned()), started_at, ended_at: None, songs: 1 }
}

/// The set-up microphones and after them the places of so many phones.
fn with_phones(players: &[PlayerConfig], phones: usize) -> Vec<PlayerConfig> {
    let first = i32::try_from(players.len()).unwrap() + 1;
    players.iter().cloned().chain((first..).take(phones).map(PlayerConfig::new)).collect()
}

/// `set_up`: the places after so many are phones', which have no device to choose.
fn room_fixture(mics: &[PlayerConfig], set_up: usize) -> Vec<uk_songbook::room::Section> {
    use uk_songbook::room::{Choice, Control::*, Page, Row, Section};
    let section = |page, key: &str, control| Section {
        page,
        rows: vec![Row { id: key.into(), label: format!("sofa.{key}"), disabled: false, control }],
    };
    vec![
        uk_songbook::room::Section {
            page: Page::Microphones,
            rows: mics
                .iter()
                .enumerate()
                .flat_map(|(place, m)| {
                    let mut rows = uk_songbook::room::microphone(m, 40, &["USB".into()], false, false);
                    rows.retain(|row| place < set_up || !["room_mics_device", "room_mics_side"].iter().any(|id| row.id.ends_with(id)));
                    rows
                })
                .chain([uk_songbook::room::default_difficulty(Difficulty::Easy)])
                .collect(),
        },
        {
            let mut sound = uk_songbook::room::sound(120, false, [80, 70, 30, 50, 0]);
            sound.rows.extend(uk_songbook::room::output("HDMI", &["HDMI".into()], Some(("1–2", &["1–2".into(), "3–4".into()]))));
            sound
        },
        uk_songbook::room::game(LyricsHiding::EveryOtherWord, false, GameSwitches::default()),
        section(Page::Video, "room_effects", Switch { value: false }),
        section(Page::Songs, "room_rescan", Button { confirm: false }),
        section(Page::Online, "room_usdb", Switch { value: true }),
        section(Page::Phones, "room_pin", Switch { value: false }),
        section(Page::Making, "room_backups", Switch { value: true }),
        section(
            Page::Language,
            "language",
            Select {
                value: "English".into(),
                choices: ["English", "Polski"].map(|name| Choice { value: name.into(), key: None }).to_vec(),
            },
        ),
        section(Page::Shortcuts, "room_pause_key", Info { text: "Esc".into() }),
        section(Page::Log, "room_show_log", Button { confirm: false }),
    ]
}
