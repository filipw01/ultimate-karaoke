# Porting `UltrastarDJ.Core` to `uk-core`

> **Status:** Current · **Last updated:** 2026-12-17

Source: `src/UltrastarDJ.Core` of Ultrastar DJ as it is on disk, including the uncommitted
`PlaybackRules.CanPlayBackgroundMusic` and its test. The C# code and its tests are the specification.

**What came later is as in DJ's branch at `ff2053f`** (the plan's decision D11, provisional; see
[the port's status](../../docs/port-status.md)): hiding lyrics, the speed round, skipping ahead, the difficulty per player,
MIX above 100 %, singers' names, the history with its sessions, ratings, keeping the screens awake, requests without limit, search by field, and what
phones hear of the songs.

The storage side is in [`uk-store`](../uk-store/PORTING.md).

Run: `cargo test` and `cargo clippy --all-targets` in `crates/`. The corpus test reads every `.txt` below
`$ULTRASTAR_SONGS` and is skipped without it.

## Files

| C# | Rust (`src/`) |
|---|---|
| `Abstractions/ISettingsStore.cs` | `settings.rs` |
| `Abstractions/ISongRepository.cs`, `ILoadFailureStore.cs` | `songs/repository.rs` |
| `Abstractions/IUsdbClient.cs`, `Songs/UsdbCatalogEntry.cs` | `songs/usdb.rs` |
| `Displays/WindowPlacement.cs` | `window_placement.rs` |
| `Game/*.cs` (11 files) | `game/*.rs`, same names; `score_rules.rs` holds the points out of `PlayerScorer.cs` |
| `History/*.cs` (9 files) | `history/*.rs`, same names; `ISingingHistoryStore` is `store.rs` |
| `Localization/Text.cs`, `TextTable.cs` | `localization/text.rs`, `text_table.rs` |
| `Playback/*.cs` (6 files) | `playback/*.rs`, same names (`IGameClock` is `game_clock.rs`) |
| `Players/*.cs` (7 files) | `players/*.rs`, same names |
| `Queue/Playlist.cs`, `SavedParty.cs` | `queue/playlist.rs`, `saved_party.rs` |
| `Sidecars/YtDlpVersion.cs` | `yt_dlp_version.rs` |
| `Songbook/*.cs` (8 files) | `songbook/*.rs`, same names |
| `Songs/UltraStarParser.cs` | `songs/ultrastar_parser.rs` |
| `Songs/YouTubeId.cs` | `songs/youtube_id.rs` |
| `Abstractions/ISongRatingStore.cs`, `Songs/SongRating*.cs` | `songs/song_ratings.rs` |
| The other `Songs/*.cs` | `songs/*.rs`, same names |
| `Timing/LatencyModel.cs`, `OutputKind.cs` | `timing/latency_model.rs` |
| `Timing/BeatMath.cs`, `SongTimeline.cs`, `SpeedRound.cs` | `timing/beat_math.rs`, `song_timeline.rs`, `speed_round.rs` |
| `Updates/ReleaseNotes.cs` | `updates.rs` |
| App: the game half of `Services/PlaybackService.cs` (countdown, tick loop, speed round, skipping, timeline), `ViewModels/BeamerViewModel.cs`, `Game/GameScene.cs`'s `Apply` | `screens/game_screens.rs`, `round.rs` |
| App: `Controls/QrCode.cs` (the matrix) | `screens/qr_code.rs` |
| – | `screens/messages.rs`: the contract with `packages/game-view` |
| – | `songs/chart_text.rs`: the text of a chart file, as the engine reads it |
| – | `Song::creator_session`: the engine's session that made the song, filled by `uk-store` |
| – | `casing.rs`: .NET's `OrdinalIgnoreCase`, `ToUpperInvariant` and character classes |

## Tests

One test here per C# test, same name in snake case. A theory is one test that goes through its rows.

| C# | Rust (`tests/core/`) | C# tests | Rows | Ported | Added |
|---|---|--:|--:|--:|--:|
| `Displays/DisplayConfigTests.cs` | – | 1 |  |  |  |
| `Displays/SingleScreenTests.cs` | – | 3 | 4 |  |  |
| `Displays/WindowPlacementTests.cs` | `window_placement_tests.rs` | 11 |  | 11 |  |
| `Game/DuetVoicesTests.cs` | `game/duet_voices_tests.rs` | 12 |  | 12 | 1 |
| `Game/GameSessionTests.cs` | `game/game_session_tests.rs` | 14 | 6 | 14 | 3 |
| `Game/LyricsMaskTests.cs` | `game/lyrics_mask_tests.rs` | 16 | 32 | 16 | 1 |
| `Game/PhraseRatingTests.cs` | `game/phrase_rating_tests.rs` | 2 | 14 | 2 |  |
| `Game/PlayerScorerTests.cs` | `game/player_scorer_tests.rs` | 26 | 10 | 26 |  |
| `Game/PodiumTests.cs` | `game/podium_tests.rs` | 6 |  | 6 |  |
| `Game/TimingAndPitchTests.cs` | `game/timing_and_pitch_tests.rs` | 22 | 9 | 22 |  |
| `History/PerformanceTests.cs` | `history/performance_tests.rs` | 13 | 7 | 12 | 1 |
| `History/PerformanceTrackerTests.cs` | `history/performance_tracker_tests.rs` | 4 |  | 4 |  |
| `History/PlayCountsTests.cs` | `history/play_counts_tests.rs` | 4 |  | 4 |  |
| `History/ScoreLinesTests.cs` | `history/score_lines_tests.rs` | 4 |  | 4 |  |
| `History/ScoreTrendTests.cs` | – (the result has a graph of the song instead, 2026-12-22) | 5 |  |  |  |
| `History/SessionSummaryTests.cs` | `history/session_summary_tests.rs` | 5 |  | 5 |  |
| `Localization/TextTableTests.cs` | `localization/text_table_tests.rs` | 7 | 2 | 7 | 1 |
| `Playback/MeterScaleTests.cs` | `playback/meter_scale_tests.rs` | 7 | 13 | 7 |  |
| `Playback/OutputPresenceTests.cs` | `playback/output_presence_tests.rs` | 5 |  | 5 |  |
| `Playback/PlaybackRulesTests.cs` | `playback/playback_rules_tests.rs` | 16 | 78 | 15 | 1 |
| `Playback/StageViewTests.cs` | `playback/stage_view_tests.rs` | 3 | 16 | 3 |  |
| `Players/CalibrationTests.cs` | `players/calibration_tests.rs` | 5 |  | 5 |  |
| `Players/InputGainScaleTests.cs` | `players/input_gain_scale_tests.rs` | 4 | 14 | 4 |  |
| `Players/MicActivityTests.cs` | `players/mic_activity_tests.rs` | 2 | 5 | 2 |  |
| `Players/MicPresenceTests.cs` | `players/mic_presence_tests.rs` | 16 | 5 | 8 |  |
| `Players/MixScaleTests.cs` | `players/mix_scale_tests.rs` | 5 | 12 | 5 |  |
| `Players/MonitorMuteTests.cs` | `players/monitor_mute_tests.rs` | 3 | 2 | 3 |  |
| `Players/PlayerDifficultyTests.cs` | `players/player_difficulty_tests.rs` | 4 |  | 4 |  |
| `Players/QuietMicWatchTests.cs` | `players/quiet_mic_watch_tests.rs` | 8 |  | 8 |  |
| `Queue/PlaylistTests.cs` | `queue/playlist_tests.rs` | 4 |  | 4 | 1 |
| `Queue/SavedPartyTests.cs` | `queue/saved_party_tests.rs` | 4 |  | 4 |  |
| `Sidecars/YtDlpVersionTests.cs` | `yt_dlp_version_tests.rs` | 2 | 7 | 2 |  |
| `Songbook/GuestRequestsTests.cs` | `songbook/guest_requests_tests.rs` | 9 |  | 9 |  |
| `Songbook/LookupAllowanceTests.cs` | `songbook/lookup_allowance_tests.rs` | 4 |  | 4 |  |
| `Songbook/PhoneMp3Tests.cs` | `songbook/phone_mp3_tests.rs` | 4 | 19 | 4 |  |
| `Songbook/PreviewClipCacheTests.cs` | `songbook/preview_clip_cache_tests.rs` | 5 |  | 5 |  |
| `Songbook/PreviewClipTests.cs` | `songbook/preview_clip_tests.rs` | 20 |  | 20 |  |
| `Songbook/RatingRoundsTests.cs` | `songbook/rating_rounds_tests.rs` | 6 | 5 | 6 |  |
| `Songbook/SongbookAddressTests.cs` | `songbook/songbook_address_tests.rs` | 4 |  | 4 |  |
| `Songbook/SongbookCatalogTests.cs` | `songbook/songbook_catalog_tests.rs` | 5 |  | 5 |  |
| `Songs/DuetDetectionTests.cs` | `songs/duet_detection_tests.rs` | 5 | 7 | 5 |  |
| `Songs/LoadFailureTests.cs` | `songs/load_failure_tests.rs` | 4 |  | 4 |  |
| `Songs/RealCorpusTests.cs` | `songs/real_corpus_tests.rs` | 1 |  | 1 |  |
| `Songs/SongDetailsTests.cs` | `songs/song_details_tests.rs` | 11 | 4 | 11 | 1 |
| `Songs/SongFacetsTests.cs` | `songs/song_facets_tests.rs` | 11 |  | 11 |  |
| `Songs/SongMarksTests.cs` | `songs/song_marks_tests.rs` | 11 |  | 11 |  |
| `Songs/SongPictureTests.cs` | `songs/song_picture_tests.rs` | 6 |  | 6 |  |
| `Songs/SongQueryTests.cs` | `songs/song_query_tests.rs` | 22 | 7 | 22 | 3 |
| `Songs/SongRatingsTests.cs` | `songs/song_ratings_tests.rs` | 14 | 7 | 14 |  |
| `Songs/SongSearchTests.cs` | `songs/song_search_tests.rs` | 10 | 35 | 10 | 2 |
| `Songs/SongValidatorTests.cs` | `songs/song_validator_tests.rs` | 9 |  | 9 |  |
| `Songs/SourceAvailabilityTests.cs` | `songs/source_availability_tests.rs` | 3 |  | 3 |  |
| `Songs/UltraStarParserTests.cs` | `songs/ultra_star_parser_tests.rs` | 17 | 13 | 17 | 2 |
| `Songs/UsdbTextFilesTests.cs` | `songs/usdb_text_files_tests.rs` | 8 | 6 | 8 |  |
| `Songs/ValueListTests.cs` | `songs/value_list_tests.rs` | 6 | 14 | 6 |  |
| `Timing/LatencyModelTests.cs` | `timing/latency_model_tests.rs` | 8 | 10 | 8 |  |
| `Timing/SongTimelineTests.cs` | `timing/song_timeline_tests.rs` | 11 |  | 11 |  |
| `Timing/SpeedRoundTests.cs` | `timing/speed_round_tests.rs` | 16 | 13 | 16 |  |
| `Updates/ReleaseNotesTests.cs` | `updates/release_notes_tests.rs` | 2 |  | 2 |  |
| **59 files** | | **475** | **376** | **456** | **16** |

Not ported, because something else does it: of `MicPresenceTests` the eight about names with ALSA's card number and about
microphones that drop out and come back (names have no number here, and `uk-audio`'s engine opens them again), of
`PerformanceTests` the name of a session without one (the page writes its day). Not carried over at all: the two display
windows, who is shown on which, and single-screen mode (`DisplayConfig`, `DisplayId`, `SingleScreen`, and the rule that Play
needs an open display). The app has one window (owner, 2026-12-17, the plan's D18).

Further tests without a C# original: `screens/` (DJ has no tests for its app layer), `songs/chart_text_tests.rs`, `chart_fixtures_tests.rs` (the 38 charts of `fixtures/charts/`, with their `dj`
entries), `settings_json_tests.rs` (settings documents as DJ writes them) and four unit tests in `casing.rs` and
`localization/text.rs`.

There was no .NET to run the C# tests next to these. Instead, all files were compared a second time, method by method,
by two review agents that had not written the port; what they found is fixed or listed below.

## Different on purpose

### Results that differ

| What | C# | Here | Why |
|---|---|---|---|
| Search, letters after `į` in the accent table | One entry of `SongSearch.AccentedLetters` ("i̇") is two characters, so every later letter maps to its neighbour: `ž`→`o`, `ť`→`u`, `ň`→`o`, `ő`→`r`, `ư`→`a`; `ỹ` is past the end and throws | Each letter maps to its own base letter, and `İ`→`i` | A bug in DJ: "Zizek" does not find "Žižek" there |
| Search, order of what is found | The chosen sort only | The best hits first (`Hit`): title or artist is the query, starts with it, a word starts with it, in the middle, with a typo; the chosen sort inside each. What is found is the same | Owner, 2026-12-23; `fixtures/song-search.json` tests this and `songbook-search.js` |
| `LyricLine.start_beat` of the second voice's first line | The beat of the first voice's last line break | 0, as the property's comment says and the chart fixtures expect | Nothing in DJ reads it |
| `Note::end_beat` with absurd numbers | Wraps | Saturates | No panic on a broken file |
| A note with a negative length | `PlayerScorer.MaxScoreUntil` throws | Counts as 0 beats there | The same |
| Folder of a song with a doubled slash (`/a//b`) | Collapsed in the paths of its media files | Kept | The same file |
| USDB file name cut inside an emoji | Half the character stays | Cut before it | A valid name; files are found by their id |
| `SongMarks::all` | In the order of marking | By song id | The same order in every file written |
| `#VIDEO` named `.divx` | Dropped: not in `UltraStarParser`'s list of video extensions | A video | AVI files under their codec's name; two of the owner's charts name one (media thread, 2026-12-19) |

### Same results, other form

- **No clock, ids or files.** `now` and new ids are arguments. `FileExistence`, `SettingsStore`, `SongRepository`,
  `LoadFailureStore`, `UsdbClient` and `UsdbCatalog` are traits; storing returns `Result`, and an
  error while a page of the USDB list is stored ends the fetch.
- **The parser takes text**, which `chart_text::decode` makes of a file's bytes. C#'s `File.ReadAllText` knows UTF-8 and
  byte order marks only; `decode` follows the engine's `decode_chart` and also reads Windows-1252, UTF-16 without a mark
  and CR line ends.
- **`SongOrder`** is new: it keeps the library's order between queries, so a key press filters and does not sort. Its
  answers are those of `SongQuery::apply`.
- **`GameScreens`** is what DJ's `PlaybackService` and `BeamerViewModel` did together, for the one game view, as one object without
  clock or thread. The core counts the 3-2-1, not the view. Every judged beat is kept until the next tick for the view, so
  none is lost. What an app does with it is in the next section.
- **Skipping ahead** needs no care for threads: DJ's scorer is read by the game tick while the UI thread jumps, here both go
  through the same lock, so `skip` corrects score and maximum at once. `GameScreens::skip` is told before the player seeks.
- **No events.** `Playlist` has a `revision()` instead of `Changed`.
- **`Option` and `Result` for -1, null and exceptions**: the playlist's active index, unknown players in `GameSession`,
  a song without notes (`NoNotes`).
- **Guest requests**: `GuestRequestStatus` carries the queue position; refusals are the enum `Refusal`, which prints as
  C#'s codes (`queued|2`, `limit|3`).
- **Search cache**: the static cache of the last search (`SongQuery.MatchesSearch`) is gone, because `apply` and
  `SongFacets::of` prepare the search once. A song's prepared text is kept in the song and follows title and artist.
- **`PlaybackState::after`** is the state machine as one function. In C# it is spread over the app's `PlaybackService`;
  its tests follow `docs/03` and that service. Its comments say what stays with the caller: unload first when a load
  replaces a song, rewind before leaving `Score`, refuse Play while busy, ignore a late end-of-file.
- **`Text`**: DJ runs with invariant globalisation, so there is no `Text.Culture`. Numbers know `{n}`, `N`, `F` and
  patterns like `0.#`. DJ's language files also format dates and durations (`{0:d MMM, HH:mm}`, `{0:m\:ss}`), only in
  texts of the app, not of the core: pass those values as finished text.
- **JSON** as DJ's `JsonSettingsStore`: camelCase, enums by name, nulls left out, missing fields get their defaults.
  DJ also writes `isEmpty` into each song mark; it is ignored when read and not written.
  Enum names must be spelled exactly (C# ignores case), times are written with 3, 6 or 9 decimals.

## The game view in the app

One `GameScreens` behind a lock. After every call send what `take_messages` gives, in its order.

| When | Call |
|---|---|
| The page's game view is ready (also after a reload) | `tell_everything`: during the scores they come again too |
| Players, microphones, names | `set_players` with everyone who has a microphone, `set_singers` with `duet_voices::singers` and `latency_model::mic_delay` |
| Song loading starts / is ready | `unload`, then `load`, and set the player to `speed()` |
| Home, Play from `Score` | Rewind the media first, then `home`, `play` |
| Every 16 ms during countdown and song | `advance` with the clock and, per player, the pitch and `mic_activity::level` |
| → `StartSong` | `set_singers` again (delays are fresh), start microphones and media at `speed()`, then `start` |
| → `SetSpeed(x)`, or `Some(x)` from `set_speed` / `set_speed_round` | Set the player's speed |
| "+10 s", "Skip to lyrics", the progress line dragged forward | `skip(reading, clock + SKIP_STEP_SEC)`, `skip(reading, lyrics_skip_target(reading)?)`, `skip(reading, sec)`; seek the player to what it answers |
| → `StopSong`, the player's end of file, or Stop | `stop`, then stop media and microphones |
| First video frame, video gone | `set_has_video` |
| The songbook starts, stops, gets another address or PIN | `set_songbook` with `SongbookCode::new(guest_url, pin)` |
| Settings | `set_settings(app_document.screen_settings())` |

## Kept although odd

- After a speed round the score screen says the speed of its last moment ("Sung at 1.49×").
- A pass judges only the beat of that moment. If the app does not get to run for longer than a beat, the beats between are
  not judged.

- `song_validator` wants a space after the note type; the parser also reads a tab there. A chart with only tabs is
  therefore "without notes" for the validator.
- A `P3` track's notes stay with the singer before it; the last of `#MP3`/`#AUDIO` and `#P1`/`#DUETSINGERP1` wins; headers
  after a blank line are not read. `fixtures/charts/README.md` has the full list.
