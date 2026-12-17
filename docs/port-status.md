# Where the port of Ultrastar DJ stands

> **Status:** Snapshot · **Last updated:** 2026-12-17

Every C# file of Ultrastar DJ's `Core`, `Media`, `Audio`, `Infrastructure` and `App`, and what became of it. The details,
with every deliberate difference, are in the `PORTING.md` of each crate, in
[packages/README.md](../packages/README.md) and, for the editor (which is the Creator Tool's), in
[PARITY.md](../packages/editor-model/PARITY.md).

| | |
|---|---|
| ✔ | Ported, with DJ's tests where it has any |
| ≠ | Not ported on purpose: something else does it |
| ◐ | In work, or half of it is there |
| ○ | Not started, and nobody has it |

Threads: **core** `thr_8bzchrv33n` · **app** `thr_i3e5ftpb3v` · **audio** `thr_e6djtgefpa` · **media**
`thr_v7f9e3q6hp` · **editor** `thr_vqu4f562yj`.

## In short

| DJ's project | C# lines | State |
|---|--:|---|
| `Core` | 3,700 | ✔ all 58 files, all 296 tests |
| `Infrastructure` | 1,700 | ✔ but `YtDlpUpdater` |
| `Audio` | 1,700 | ✔ all files, all 39 tests |
| `Media` | 3,000 | ◐ written and in test (media), not committed. One file is missing: the system's default output |
| `App/Services` | 6,000 | ◐ The library, USDB, marks and loading work; playback, displays, outputs and microphones are in work or open |
| `App/ViewModels`, `Views`, `Controls` | 9,200 + XAML | ◐ The library and three panels exist as Solid pages; the DJ's card, queue, preview, players, outputs, displays and songbook panels do not |

**Not started and held by nobody** — the list to hand out:

| What | From | Needs |
|---|---|---|
| Playback: one song from Load to Score, with media, microphones and screens together | `PlaybackService.cs` (900 lines) | `uk-media`, `GameScreens`, `uk-app`'s microphones. `GameScreens` has the rules, the app's `party.rs` the states; what is missing starts and stops the rest in the right order |
| The display windows | `DisplayService.cs`, `IDisplayService.cs`, `BeamerWindow` | `uk-video-layer`, `@uk/game-view` |
| The single-screen mode | `DjWindow` (the game over the window), `DisplayService` | The display windows |
| Background music | `BackgroundMusicService.cs` | `uk-media`'s third channel. New in DJ, not committed there |
| Updates of the app, "What's new" | `UpdateService.cs`, `AboutWindow` | Phase 7. The notes' parser is ported |
| yt-dlp: version, hint, update | `YtDlpService.cs`, `YtDlpUpdater.cs` | `uk-http`. Not optional: YouTube breaks an old yt-dlp within weeks (spike S1) |
| Thumbnails from YouTube | `ThumbnailService.cs` | `uk-http` |
| The system's default output by name | `SystemDefaultOutput.cs` | For "System default (Speakers)" and for the mixer to choose the same device as mpv |
| The DJ's screens: Game Player card, queue and requests, preview player, players, outputs, displays, songbook, USDB account | The view models below | Their Rust halves; the app has the commands for queue, requests and USDB |

## Which state of Ultrastar DJ is the reference (open question O3)

**Read from:** the checkout `~/Projekty/Ultrastar-DJ` on 2026-12-16, `main` at **`da8a41b`**, *with* its uncommitted
changes. They are one piece of work: background music between songs, and whole songs on the guests' phones in place of the
YouTube link.

| Uncommitted in DJ | In this repository |
|---|---|
| `Core/Playback/PlaybackRules.cs` (`CanPlayBackgroundMusic`) and its test | ✔ with the changes |
| `Infrastructure/Songbook/songbook.html`, `songbook-dj.html`, `phone.js` (new) | ✔ with the changes, byte for byte |
| `Infrastructure/Songbook/SongbookServer.cs`, `ISongbookBackend.cs`, `PhoneAudioSource.cs` (new) and its tests | ✔ with the changes |
| `App/Services/SongbookService.cs` | ✔ with the changes |
| `App/Services/AppSettingsService.cs` (`DisableBackgroundMusic`) | ✔ in the settings document; no switch yet |
| The 13 language files (4 texts new, 3 gone) | ✔ with the changes; none of DJ's texts is missing |
| `Media/MediaChannel.cs` (the third channel) | ◐ in `uk-media` |
| `App/Services/OutputsService.cs` (background music at half the game's volume), `MediaService.cs`, `BackgroundMusicService.cs` (new), `DjWindowViewModel.cs`, `DjWindow.axaml`, `App.axaml.cs` | ○ read, not ported |

**Not read, and much more than that:** DJ has finished work on other branches that is not on `main`. The branch
`bb/combined-test-copy-of-sprints-40-47` (`ff2053f`, all committed) is 21 commits ahead of `da8a41b`: 182 files,
+14,800 lines. It replaces the uncommitted work above by its own version of it (`0583b71`, `2a4c8b7`, `9acbace`).

| In that branch | Touches what is ported already |
|---|---|
| Singing sessions, score history, summary, charts, play counts, scores over time on the score screen | `GameSession`, the database (new tables), the library's columns, `@uk/game-view` |
| Difficulty per player; a skipped song counts only what was sung; one rule for "sung to the end" | `PlayerConfig`, the scorer |
| Lyrics-hiding slider; Speed round as a switch of its own, 0.75×–1.5×, with a 3-2-1 before each drop | `PlaybackMode`, the round in `GameScreens`, `@uk/game-view`, the DJ's phone |
| Skip forward in a song | `GameScreens::jump` exists for it |
| Songbook: ratings from phones, unlimited requests, search by artist or title, songs as tracks to scrub through, full-screen QR code | Requests, catalog, server, all three pages |
| Background music between songs | As above |
| MIX above 100 %; microphones stay assigned when a wireless receiver drops out; singers heard again on Linux; the screen stays awake | `uk-audio`, players |

So the owner has to say which one counts: **`da8a41b` with the uncommitted changes** (what is ported), or
**`ff2053f`** (what the owner tested last). In the second case the changes are a job of their own, best done before
playback and the DJ's screens are built, because they change what both look like. The differences per file come from
`git diff da8a41b ff2053f`.

## `Core` → `crates/uk-core`

All files are ported. Where a file went is in [its table](../crates/uk-core/PORTING.md#files).

| C# | Here | State |
|---|---|---|
| `Abstractions/` `ISettingsStore`, `ISongRepository`, `ILoadFailureStore`, `IUsdbClient` | `settings.rs`, `songs/repository.rs`, `songs/usdb.rs` | ✔ |
| `Displays/` `DisplayConfig`, `DisplayId`, `SingleScreen`, `WindowPlacement` | `displays/` | ✔ |
| `Game/` `Difficulty`, `DuetVoices`, `GameSession`, `NoteLaneGeometry`, `PhraseRating`, `PitchMatching`, `PitchRingBuffer`, `PlaybackMode`, `PlayerScorer`, `Podium` | `game/` | ✔ |
| `Localization/` `Text`, `TextTable` | `localization/` | ✔ |
| `Playback/` `IGameClock`, `MeterScale`, `OutputPresence`, `PlaybackRules`, `PlaybackState`, `StageView` | `playback/` | ✔ |
| `Players/` `DjMicConfig`, `InputGainScale`, `MicActivity`, `MicPresence`, `PlayerConfig` | `players/` | ✔ |
| `Queue/` `Playlist`, `SavedParty` | `queue/` | ✔ The app uses a queue of its own (`party.rs`): entries have ids and singers |
| `Sidecars/YtDlpVersion` | `yt_dlp_version.rs` | ✔ |
| `Songbook/` `GuestRequests`, `SongbookAddress`, `SongbookCatalog` | `songbook/` | ✔ |
| `Songs/` `LoadFailure`, `Song`, `SongCheck`, `SongFacets`, `SongMarks`, `SongPicture`, `SongQuery`, `SongSearch`, `SongSummary`, `SongValidator`, `SourceAvailability`, `UltraStarParser`, `UsdbCatalogEntry`, `UsdbTextFiles`, `ValueList`, `YouTubeId` | `songs/` | ✔ |
| `Timing/` `BeatMath`, `LatencyModel`, `OutputKind`, `SongTimeline` | `timing/` | ✔ |
| `Updates/ReleaseNotes` | `updates.rs` | ✔ |

## `Infrastructure` → `uk-store`, `uk-usdb`, `uk-songbook`

| C# | Here | State |
|---|---|---|
| `AppPaths.cs` | `uk-store/app_paths.rs` | ✔ The folder is `UltimateKaraoke` |
| `Library/FileSystemExistence.cs` (with `SongNotesLoader`) | `uk-store/chart_file.rs` | ✔ |
| `Library/LocalFolderScanner.cs` | `uk-store/folder_scanner.rs` | ✔ and a watcher, which DJ does not have |
| `Library/SqliteSongRepository.cs`, `SqliteLoadFailureStore.cs` | `uk-store/database.rs`, `song_repository.rs`, `load_failure_store.rs` | ✔ |
| `Settings/JsonSettingsStore.cs`, `SettingsBackup.cs` | `uk-store/settings_store.rs`, `settings_backup.rs` | ✔ |
| `SidecarLocator.cs` | `uk-store/sidecar_locator.rs` | ✔ |
| `Songbook/CloudflareTunnel.cs` | `uk-songbook/tunnel.rs` | ✔ |
| `Songbook/ISongbookBackend.cs` | `uk-songbook/backend.rs` | ✔ |
| `Songbook/PhoneAudioSource.cs` | `uk-songbook/phone_audio.rs` | ✔ |
| `Songbook/SongbookServer.cs` | `uk-songbook/server.rs`, `catalog.rs` | ✔ |
| `Usdb/SqliteUsdbCatalog.cs` | `uk-store/usdb_catalog.rs` | ✔ |
| `Usdb/UsdbClient.cs`, `UsdbHtml.cs` | `uk-usdb/client.rs`, `html.rs` | ✔ |
| `YtDlpUpdater.cs` | – | ○ |

## `Audio` → `crates/uk-audio`

| C# | Here | State |
|---|---|---|
| `IAudioBackend.cs` | `backend.rs` | ✔ |
| `Dsp/SampleRing.cs`, `YinDetector.cs` | `dsp/` | ✔ |
| `Mics/MicEngine.cs`, `MicPipeline.cs` | `mics/` | ✔ The noise gate judges blocks of a fixed size, on purpose |
| `Monitor/LatencyTest.cs`, `MonitorMixer.cs`, `SyncClicks.cs` | `monitor/` | ✔ |
| `PortAudio/DeviceWatchdog.cs`, `PortAudioBackend.cs` | `port_audio/` | ✔ Windows and macOS written over; they compile, never run |

## `Media` → `crates/uk-media`

Everything here is the media thread's, in test and not committed yet, so `◐` although the port is written. 91 tests; DJ's
52 are among them, but the one for `StreamRetry` and the one for `FrameBuffer`, whose classes are gone.

| C# | Here | State |
|---|---|---|
| `IMediaPlayer.cs`, `MediaTypes.cs` | `player.rs`, `types.rs` | ◐ |
| `MediaChannel.cs` | `channel.rs` | ◐ |
| `MediaPlan.cs` | `plan.rs` | ◐ |
| `MediaGameClock.cs`, `ClockFollower.cs` | `clock.rs`, `follower.rs` | ◐ |
| `FrameBuffer.cs`, `FrameBus.cs` | `frames.rs` | ◐ One pool that windows read without a copy |
| `MpvPlayer.cs`, `MpvPlayerFactory.cs` | `mpv/player.rs`, `mpv/stream.rs`, `mpv/mod.rs` | ◐ |
| `Native/CLocale.cs`, `LibMpv.cs`, `NativeLibraryLoader.cs` | `mpv/api.rs` | ◐ |
| `OutputKinds.cs` | `outputs.rs` | ◐ PipeWire before PulseAudio, on purpose (spike S1) |
| `PlaybackError.cs` | `playback_error.rs` | ◐ |
| `StreamRetry.cs` | `youtube/reader.rs` | ≠ YouTube is read in pieces; a refused address is looked up again in the middle of a song |
| `YouTubeStreams.cs` | `youtube/streams.rs`, `youtube/resolver.rs` | ◐ |
| `SystemDefaultOutput.cs` | – | ○ |

## `App/Services`

"App" is `apps/desktop/src-tauri/src`; `uk-app` is being started by the audio thread and is not in the repository yet.

| C# | Here | State |
|---|---|---|
| `AppSettingsService.cs` | `uk-store/documents.rs`, app `desktop.rs` | ◐ Theme, tooltips, difficulty, columns, note bars, grid lines, effects, marks shown or hidden. Open: background music, the Game Player's place |
| `AudioInputService.cs` | `uk-audio/mics/device_watch.rs`; the rest in `uk-app` | ◐ audio: microphones for a song and for the test, the device poll, what is plugged in |
| `BackgroundMusicService.cs` | – | ○ |
| `ConnectivityService.cs` | App `usdb.rs` | ✔ app. One address is asked; DJ also listens to the system's network events |
| `DisplayService.cs`, `IDisplayService.cs` | – | ○ The rules for one screen and for window places are in `uk-core` |
| `DjMicService.cs` | `uk-app` | ◐ audio: it has the mixer and the engine for it; whether the DJ mic is in their module is for them to say |
| `FileReveal.cs` | App `commands.rs`, `system.rs` | ≠ Tauri's opener |
| `LibraryService.cs` | `uk-store/library.rs` | ✔ |
| `LoadFailureService.cs` | App `loading.rs` (`Failures`) | ✔ app |
| `MediaService.cs` | – | ○ Three channels made at the start; comes with playback |
| `NotificationService.cs` | App `desktop.rs` (`Notice`), page `ui/toasts.tsx` | ✔ app. Success and warning; the kind for a guest's request is missing |
| `OutputsService.cs` | `uk-app` | ◐ audio: outputs' settings and latency; that a pulled device is replaced and comes back is `uk-core`'s rule (`output_presence`) |
| `PlaybackService.cs` | `uk-core/screens/` (countdown, rounds, scoring, speed round), app `party.rs`, `stage.rs` (states, loading) | ◐ The middle is missing: media, microphones and screens driven together |
| `PlayersService.cs` | App `party.rs` (who sings), `uk-app` (microphones and settings) | ◐ app, audio |
| `SongbookService.cs` | `uk-songbook` (settings, start, link, texts, requests), `uk-app/songbook` (library, party, the DJ's phone) | ◐ core: written and tested, waits for `uk-app`; then app wires it in |
| `SongImages.cs` | App `details.rs` (`picture://`) | ✔ app. Pictures on this computer; see thumbnails |
| `SongMarksService.cs` | App `desktop.rs` | ✔ app |
| `SongResolver.cs` | App `loading.rs` | ✔ app |
| `SyncTestService.cs` | `uk-audio/monitor`, the flash in `@uk/game-view` | ◐ audio: calibration in `uk-app`; `GameScreens` sends `syncTest` |
| `ThumbnailService.cs` | – | ○ |
| `UpdateService.cs` | – | ○ Phase 7: Tauri's updater |
| `UsdbService.cs`, `UsdbTextDownloader.cs`, `UsdbTextStore.cs` | `uk-usdb/service.rs`, `text_downloader.rs`, `text_store.rs`; app `usdb.rs` | ✔ core, app. No page yet |
| `YtDlpService.cs` | – | ○ |

## The screens: `App/ViewModels`, `Views`, `Controls`

Here nothing is ported line by line: the pages are new (Solid), DJ says what they do. "Page" is `apps/desktop/src`.

| Screen | C# | Here | State |
|---|---|---|---|
| Main window: panels, keys, modes, "keep open?" | `DjWindowViewModel`, `DjWindow`, `ShortcutList`, `Localization/Shortcuts`, `WindowMemory`, `SidebarPanelConverters` | Page `app.tsx`, `shortcuts.ts`, `panels/shortcuts.tsx`; app `placement.rs` | ◐ app: the window, the panels and the library's keys. Open: the keys for playing, the game over the window |
| Library table, search, filters | `LibraryViewModel`, `LibraryView`, `FacetConverters`, `Library/LibraryColumn`, `LibraryTableLayout` | Page `library/`; app `library_view.rs` | ✔ app. Loading, queueing and preview from the table are open |
| Song details | `SongDetailsViewModel`, `SongDetailsView` | Page `library/details.tsx`; app `details.rs` | ✔ app |
| Layout panel | `LayoutPanelViewModel` | Page `panels/layout.tsx` | ✔ app |
| Song Sources | `SourcesPanelViewModel` | Page `panels/sources.tsx`; app `usdb_commands.rs` | ◐ app: folders. The USDB account has its commands and no page |
| Settings | `SettingsPanelViewModel` | Page `panels/settings.tsx`; app `system.rs` | ◐ app: the first settings. Backup, restore and folders have their commands and no page; YouTube (yt-dlp) and updates are open |
| About | `AboutWindow` | – | ○ |
| Game Player card | `NowPlayingViewModel`, `NowPlayingView`, `Controls/MeterFader`, `SeekStrip`, `Spinner`, `VideoSurface`, `LevelMeter` | App `party.rs`, `stage.rs` say what it shows | ○ the page |
| Who sings a duet | `DuetSingersViewModel`, `Controls/ToggleRadioButton` | App `party.rs` (`set_who_sings`) | ○ the page |
| Queue and requests | `QueueViewModel`, `QueueView` | App `party.rs` | ○ the page |
| Preview player | `PreviewViewModel`, `PreviewView` | – | ○ |
| DJ mic | `DjMicViewModel` | – | ○ |
| Audio Input (players, mic test) | `PlayersPanelViewModel`, `PlayerConverters`, `Controls/Fader` | – | ○ |
| Audio Output (devices, latency, test sync, calibration) | `AudioOutputPanelViewModel` | – | ○ |
| Game Displays | `DisplaysPanelViewModel`, `Controls/ScreensPicture` | – | ○ |
| Songbook panel | `SongbookPanelViewModel` | `uk-songbook` (`Songbook::status` has every field) | ○ the page |
| The singers' screen | `BeamerViewModel`, `BeamerWindow`, `DisplayView`, `Controls/GameOverlayControl`, `StarShower`, `SyncFlash`, `QrCode`, `Game/GameScene`, `ScoreEffects`, `NoteBarStyle` | `uk-core/screens/`, `@uk/game-view` | ✔ core, editor. Nobody has seen it in the app: the windows are open |

Not ported, because the web view or Solid does it: `ViewLocator`, `ViewModelBase`, `BoolConverters`,
`PlaceholderPanelViewModel`, `Controls/FitWidestItem`, `GrabCursors`, `Icon`. `Localization/T`, `Translations` and
`BuildInfo` are the app's `texts.rs` and the page's `texts.ts`.

| Diagnostics | State |
|---|---|
| `MemoryLog.cs`, `UiHangLog.cs`, `Game/FrameMonitor.cs` | ○ `FrameMonitor` is not only for developers: it suggests "Reduce effects" when a computer is too slow |
| `SoakTest.cs` | ○ The app's `--check` is the place for it |
| `TranslationEditor.cs` | ○ The owner's tool for the 13 languages |
| `UiInspector.cs` | ≠ The web view has an inspector |
