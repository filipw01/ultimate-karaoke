//! The settings documents, in Ultrastar DJ's format. `X::load` gives what is stored or what a first start begins with; a
//! field that a stored document does not have (it is from an older version) gets the `Default` of its type.

use std::collections::BTreeMap;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uk_core::displays::{DisplayConfig, DisplayId, SingleScreenMode, WindowPlacement};
use uk_core::game::Difficulty;
use uk_core::players::{DjMicConfig, PlayerConfig};
use uk_core::queue::SavedParty;
pub use uk_core::screens::NoteBarStyle;
use uk_core::screens::ScreenSettings;
use uk_core::settings::SettingsStore;
use uk_core::songs::{SongMark, SongSource, StoreError, UsdbTextsMode};

/// A settings document with its file name.
pub trait Document: Serialize + DeserializeOwned {
    const NAME: &str;

    fn first_start() -> Self;

    fn load(settings: &impl SettingsStore) -> Self {
        settings.load(Self::NAME, Self::first_start())
    }

    fn save(&self, settings: &impl SettingsStore) -> Result<(), StoreError> {
        settings.save(Self::NAME, self)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppDocument {
    pub light_theme: bool,
    pub difficulty: Difficulty,
    /// Before latencies were kept per output: [`OutputsDocument::adopt_lyrics_offset`].
    pub lyrics_offset_ms: f64,
    pub now_playing_hidden: bool,
    pub hide_tooltips: bool,
    pub note_bar_style: NoteBarStyle,
    pub hide_grid_lines: bool,
    pub reduce_effects: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub now_playing_x: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub now_playing_y: Option<f64>,
    /// `None`: [`LibraryColumn::DEFAULT_VISIBLE`]. Read and write it with [`columns`](Self::columns).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visible_columns: Option<Vec<LibraryColumn>>,
    /// The Tags column, apart from the others: Ultrastar DJ versions that do not know the name would reset all settings.
    pub show_tags_column: bool,
    /// Plays, Ratings, Liked and Accuracy are apart too, for the same reason: see [`columns`](Self::columns).
    pub hide_plays_column: bool,
    pub show_ratings_column: bool,
    pub show_liked_column: bool,
    pub show_accuracy_column: bool,
    pub disable_background_music: bool,
    pub show_broken_songs: bool,
    pub hide_blacklisted_songs: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dj_window: Option<WindowPlacement>,
    /// The interface language's code ("pl"); `None` until it was chosen on the first start.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
}

impl Default for AppDocument {
    fn default() -> Self {
        Self {
            light_theme: false,
            difficulty: Difficulty::Easy,
            lyrics_offset_ms: 0.0,
            now_playing_hidden: false,
            hide_tooltips: false,
            note_bar_style: NoteBarStyle::White,
            hide_grid_lines: false,
            reduce_effects: false,
            now_playing_x: None,
            now_playing_y: None,
            visible_columns: None,
            show_tags_column: false,
            hide_plays_column: false,
            show_ratings_column: false,
            show_liked_column: false,
            show_accuracy_column: false,
            disable_background_music: false,
            show_broken_songs: false,
            hide_blacklisted_songs: false,
            dj_window: None,
            language: None,
        }
    }
}

impl Document for AppDocument {
    const NAME: &str = "app";

    /// Light, Easy (a party, not a contest), dark note bars (they read on bright and dark videos), broken songs listed
    /// (marked), the Game Player window closed.
    fn first_start() -> Self {
        Self {
            light_theme: true,
            note_bar_style: NoteBarStyle::Black,
            show_broken_songs: true,
            now_playing_hidden: true,
            ..Self::default()
        }
    }
}

impl AppDocument {
    /// The library's columns, the ones kept apart included, in [`LibraryColumn::ALL`]'s order.
    pub fn columns(&self) -> Vec<LibraryColumn> {
        let listed = self.visible_columns.as_deref().unwrap_or(&LibraryColumn::DEFAULT_VISIBLE);
        let shown = |column: &LibraryColumn| match column {
            LibraryColumn::Tags => self.show_tags_column,
            LibraryColumn::Plays => !self.hide_plays_column,
            LibraryColumn::Ratings => self.show_ratings_column,
            LibraryColumn::Liked => self.show_liked_column,
            LibraryColumn::Accuracy => self.show_accuracy_column,
            listable => listed.contains(listable),
        };
        LibraryColumn::ALL.into_iter().filter(shown).collect()
    }

    pub fn set_columns(&mut self, columns: &[LibraryColumn]) {
        let shown = |column| columns.contains(&column);
        self.show_tags_column = shown(LibraryColumn::Tags);
        self.hide_plays_column = !shown(LibraryColumn::Plays);
        self.show_ratings_column = shown(LibraryColumn::Ratings);
        self.show_liked_column = shown(LibraryColumn::Liked);
        self.show_accuracy_column = shown(LibraryColumn::Accuracy);
        let listed = LibraryColumn::ALL.into_iter().filter(|c| !c.is_kept_apart() && shown(*c));
        self.visible_columns = Some(listed.collect());
    }

    /// What the singers' screens need of it.
    pub fn screen_settings(&self) -> ScreenSettings {
        ScreenSettings {
            note_bar_style: self.note_bar_style,
            hide_grid_lines: self.hide_grid_lines,
            reduce_effects: self.reduce_effects,
        }
    }
}

/// The library table's optional columns (Title is always shown).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LibraryColumn {
    Artist,
    Year,
    Language,
    Genre,
    Tags,
    Edition,
    Creator,
    Bpm,
    Rating,
    Source,
    Media,
    /// How often it was sung.
    Plays,
    /// How many guests rated it.
    Ratings,
    /// Their stars for the song.
    Liked,
    /// Their stars for how well its notes and timing fit.
    Accuracy,
}

impl LibraryColumn {
    pub const ALL: [Self; 15] = [
        Self::Artist,
        Self::Year,
        Self::Language,
        Self::Genre,
        Self::Tags,
        Self::Edition,
        Self::Creator,
        Self::Bpm,
        Self::Rating,
        Self::Source,
        Self::Media,
        Self::Plays,
        Self::Ratings,
        Self::Liked,
        Self::Accuracy,
    ];

    pub const DEFAULT_VISIBLE: [Self; 7] =
        [Self::Artist, Self::Year, Self::Language, Self::Genre, Self::Rating, Self::Source, Self::Media];

    /// Never in [`AppDocument::visible_columns`]: an Ultrastar DJ that does not know the name would reset all settings.
    fn is_kept_apart(self) -> bool {
        matches!(self, Self::Tags | Self::Plays | Self::Ratings | Self::Liked | Self::Accuracy)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayersDocument {
    pub players: Vec<PlayerConfig>,
}

impl Document for PlayersDocument {
    const NAME: &str = "players";

    fn first_start() -> Self {
        Self { players: (1..=PlayerConfig::MAX_PLAYERS).map(PlayerConfig::new).collect() }
    }

    /// Always four players. An old single calibration is moved to its output, the old difficulty of all to the players
    /// without one, and the document saved in the new shape.
    fn load(settings: &impl SettingsStore) -> Self {
        let mut document = settings.load(Self::NAME, Self::first_start());
        if document.players.len() != PlayerConfig::MAX_PLAYERS as usize {
            document = Self::first_start();
        }

        let has_old_calibration = document.players.iter().any(|player| player.calibrated_total_ms.is_some());
        if has_old_calibration {
            document.players = document.players.into_iter().map(PlayerConfig::migrated).collect();
        }
        let app = settings.load(AppDocument::NAME, Value::Null);
        let was_given = old_difficulty(&app).is_some_and(|of_all| document.give_difficulty(of_all));
        if (has_old_calibration || was_given)
            && let Err(e) = document.save(settings)
        {
            log::warn!("The players could not be saved in their new shape: {e}");
        }

        document
    }
}

impl PlayersDocument {
    /// For the players without one of their own. `false`: there are none.
    pub(crate) fn give_difficulty(&mut self, difficulty: Difficulty) -> bool {
        let without = self.players.iter_mut().filter(|player| player.difficulty.is_none());
        without.map(|player| player.difficulty = Some(difficulty)).count() > 0
    }
}

/// The one for everybody, which [`AppDocument`] had before each player got their own. `None` too when it is the default.
pub(crate) fn old_difficulty(app: &Value) -> Option<Difficulty> {
    let of_all = Difficulty::deserialize(app.get("difficulty")?).ok()?;
    (of_all != Difficulty::default()).then_some(of_all)
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OutputsDocument {
    pub game: ChannelOutput,
    pub preview: ChannelOutput,
    /// Output latency by [`ChannelOutput::key`].
    pub latency_ms: BTreeMap<String, f64>,
}

impl Document for OutputsDocument {
    const NAME: &str = "outputs";

    fn first_start() -> Self {
        Self::default()
    }
}

impl OutputsDocument {
    /// The old global "Lyrics offset" (position + offset) becomes the latency of the output the game plays on, once. The
    /// caller saves both documents if this returns `true`.
    pub fn adopt_lyrics_offset(&mut self, app: &mut AppDocument, game_output_key: &str) -> bool {
        let adopt = self.latency_ms.is_empty() && app.lyrics_offset_ms != 0.0;
        if adopt {
            self.latency_ms.insert(game_output_key.to_owned(), -app.lyrics_offset_ms);
            app.lyrics_offset_ms = 0.0;
        }

        adopt
    }
}

/// Where one of the two players (game, preview) is heard.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChannelOutput {
    /// mpv's name of the device.
    pub mpv_device_id: String,
    pub device_channels: i32,
    /// First channel of the pair on a device with several.
    pub channel_offset: i32,
    pub gain: f64,
    /// The device's name when it was chosen — for "LG TV (not connected)" while it is unplugged.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl ChannelOutput {
    /// mpv's id of the system's default output.
    pub const SYSTEM_DEFAULT: &str = "auto";

    /// Identifies an output in [`OutputsDocument::latency_ms`] and [`PlayerConfig::calibrations`].
    pub fn key(&self) -> String {
        format!("{}|{}", self.mpv_device_id, self.channel_offset)
    }
}

impl Default for ChannelOutput {
    /// The system's speaker at 80 %: room to turn up without leaving the slider's range.
    fn default() -> Self {
        Self { mpv_device_id: Self::SYSTEM_DEFAULT.to_owned(), device_channels: 2, channel_offset: 0, gain: 0.8, name: None }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DisplaysDocument {
    pub beamer1: DisplayConfig,
    pub beamer2: DisplayConfig,
    pub single_screen: SingleScreenMode,
}

impl Default for DisplaysDocument {
    fn default() -> Self {
        Self {
            beamer1: DisplayConfig::new(DisplayId::Beamer1, Vec::new()),
            beamer2: DisplayConfig::new(DisplayId::Beamer2, Vec::new()),
            single_screen: SingleScreenMode::Automatic,
        }
    }
}

impl Document for DisplaysDocument {
    const NAME: &str = "displays";

    fn first_start() -> Self {
        Self::default()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SourcesDocument {
    pub sources: Vec<SongSource>,
    /// USDB switched off in Song Sources.
    pub usdb_hidden: bool,
}

impl Document for SourcesDocument {
    const NAME: &str = "sources";

    fn first_start() -> Self {
        Self::default()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SongbookDocument {
    pub port: u16,
    pub pin_enabled: bool,
    pub pin: String,
    pub auto_start: bool,
    pub requests_closed: bool,
    /// Guests connect through the public link instead of the Wi-Fi.
    pub public_link: bool,
}

impl SongbookDocument {
    const PORT: u16 = 4747;
}

impl Default for SongbookDocument {
    fn default() -> Self {
        Self {
            port: Self::PORT,
            pin_enabled: false,
            pin: new_pin(),
            auto_start: false,
            requests_closed: false,
            public_link: false,
        }
    }
}

impl Document for SongbookDocument {
    const NAME: &str = "songbook";

    /// Guests on the Wi-Fi find it at once. Nothing is on the internet until the DJ wants that.
    fn first_start() -> Self {
        Self { auto_start: true, ..Self::default() }
    }
}

/// Four random digits.
pub fn new_pin() -> String {
    // Without random numbers the PIN is still one the DJ can change; it is off until switched on.
    format!("{:04}", getrandom::u32().unwrap_or_default() % 10_000)
}

/// The USDB login. The password is stored as plain text, so this document is in no backup.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UsdbDocument {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    /// The whole catalog was fetched once; from then on only the changes.
    pub full_sync_done: bool,
}

/// Without the password: this may end up in a log.
impl std::fmt::Debug for UsdbDocument {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UsdbDocument")
            .field("username", &self.username)
            .field("full_sync_done", &self.full_sync_done)
            .finish_non_exhaustive()
    }
}

impl Document for UsdbDocument {
    const NAME: &str = "usdb";

    fn first_start() -> Self {
        Self::default()
    }
}

/// Which USDB song texts are kept on this computer, and where.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UsdbTextsDocument {
    pub mode: UsdbTextsMode,
    /// `None`: `usdb/` in the app's cache.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    pub paused: bool,
}

impl Default for UsdbTextsDocument {
    fn default() -> Self {
        Self { mode: UsdbTextsMode::Loaded, folder: None, paused: false }
    }
}

impl Document for UsdbTextsDocument {
    const NAME: &str = "usdb-texts";

    fn first_start() -> Self {
        Self::default()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MarksDocument {
    pub marks: Vec<SongMark>,
}

impl Document for MarksDocument {
    const NAME: &str = "marks";

    fn first_start() -> Self {
        Self::default()
    }
}

impl Document for SavedParty {
    const NAME: &str = "party";

    fn first_start() -> Self {
        Self::default()
    }
}

impl Document for DjMicConfig {
    const NAME: &str = "dj-mic";

    fn first_start() -> Self {
        Self::default()
    }
}
