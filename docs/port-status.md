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
| `Core` | 3,700 | ✔ all files and tests of `da8a41b`, and of `ff2053f` |
| `Infrastructure` | 1,700 | ✔ all files |
| `Audio` | 1,700 | ✔ all files, all 39 tests |
| `Media` | 3,000 | ✔ all files and tests. Open: the system's default output on Windows and macOS |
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
| The system's default output by name, on Windows and macOS | `SystemDefaultOutput.cs` | For "System default (Speakers)" and for the mixer to choose the same device as mpv. Linux has it |
| The DJ's screens: Game Player card, queue and requests, preview player, players, outputs, displays, songbook, USDB account | The view models below | Their Rust halves; the app has the commands for queue, requests and USDB |

## Which state of Ultrastar DJ is the reference (open question O3)

**Read from:** the checkout `~/Projekty/Ultrastar-DJ` on 2026-12-16, `main` at **`da8a41b`**, *with* its uncommitted
changes. They are one piece of work: background music between songs, and whole songs on the guests' phones in place of the
YouTube link.

| Uncommitted in DJ | In this repository |
|---|---|
| `Core/Playback/PlaybackRules.cs` (`CanPlayBackgroundMusic`) and its test | ✔ with the changes |
| `Infrastructure/Songbook/songbook.html`, `songbook-dj.html`, `phone.js` (new) | ✔ byte for byte, by now as at `ff2053f` |
| `Infrastructure/Songbook/SongbookServer.cs`, `ISongbookBackend.cs`, `PhoneAudioSource.cs` (new) and its tests | ✔ with the changes |
| `App/Services/SongbookService.cs` | ✔ with the changes |
| `App/Services/AppSettingsService.cs` (`DisableBackgroundMusic`) | ✔ in the settings document; no switch yet |
| The 13 language files (4 texts new, 3 gone) | ✔ with the changes; none of DJ's texts is missing |
| `Media/MediaChannel.cs` (the third channel) | ◐ in `uk-media` |
| `App/Services/OutputsService.cs` (background music at half the game's volume), `MediaService.cs`, `BackgroundMusicService.cs` (new), `DjWindowViewModel.cs`, `DjWindow.axaml`, `App.axaml.cs` | ○ read, not ported |

**Not ported, and much more than that:** DJ has finished work on another branch that is not on `main`:
`bb/combined-test-copy-of-sprints-40-47-thr_9pcn3t4bqu`, at **`ff2053f`** (2026-12-16, all committed), 21 commits and
+14,800 lines ahead of `da8a41b`. Its background music is the same work as the uncommitted changes above, later and on top
of the rest. The owner has to say which one counts. What the second would mean is below.

**Provisional decision (the plan's D11, 2026-12-17):** the port follows `ff2053f`, all of it, feature by feature in the order
below. What is marked **ported** is in the crates, each feature in commits of its own; if the owner chooses `da8a41b`, they are
reverted.

### What `da8a41b..ff2053f` would bring

Oldest first. **Lines** are C#, XAML and pages added, and tests added; docs and the 13 language files are not counted.
**Port the state at `ff2053f`, feature by feature, not commit by commit:** later commits rewrite earlier ones.

| | |
|---|---|
| **FIX** | Repairs something we have ported, so our code has the fault now |
| fix | Repairs something that only exists in this branch: part of porting that feature |

| Commit | What it changes | Lands in | Tests with it | Who | Lines |
|---|---|---|---|---|--:|
| `9ce3c05` **ported** Hiding lyrics, speed round as a switch | One level 0–5 replaces No lyrics, First word and Word blackout; the speed round can be combined with it. `PlaybackMode` goes; the DJ's phone sends `lyricsHiding` and `isSpeedRound` | `uk-core` `game/`, `screens/` (the message to the displays), `@uk/game-view` (lyrics), `uk-songbook` (phone, commands), `uk-app` `stage`, page: player card | `LyricsMaskTests` | core, editor (game-view), audio (`stage`), app | 302 + 142 |
| `9ab3adf` **ported** Speed round 0.75×–1.5× | Other ramps, slow at first; 3-2-1 before each drop | `uk-core` `timing/` and `screens/game_screens.rs` (has the old 1×–2× ramps), `@uk/game-view`, player card | `SpeedRoundTests` | core, editor, app | 196 + 191 |
| `e4ee706` **ported** Skip forward | +10 s, "Skip to lyrics", dragging the progress line, keys, phone. Skipped notes count neither as missed nor in the maximum | `uk-core` scorer, session, rules, `GameScreens::jump` (it has the old rule); `uk-media` (one seek for all streams), `uk-app` `stage`, `uk-songbook`, player card, shortcuts | `GameSession`, `PlayerScorer`, `PlaybackRules`, `MediaChannel`, `MediaGameClock` | core, media, audio, app | 494 + 363 |
| `d277c45` **rule ported** Screens stay awake | While a display is open or a song runs. Windows, macOS and D-Bus calls | The rule in `uk-core`; the calls in the app or a small crate (new dependency on Linux: D-Bus) | `LinuxIdleInhibitor`, `ScreenWakeLock`, `PlaybackRules` | app | 533 + 148 |
| `9e55a26` **ported** Requests without limit, search by field | No more "3 open requests"; search in title, artist or both, desktop and phones; one shared script for both pages | `uk-core` `songbook/guest_requests.rs`, `songs/song_search.rs`, `song_query.rs`; `uk-songbook` pages; library page | `GuestRequests`, `SongFacets`, `SongSearch` | core, app | 278 + 74 |
| `1361cf4` **ported** Ratings from phones | Two rows of stars after a song was sung through; three library columns; in song details | `uk-core` (`RatingRounds`, `SongRatings`, sorting), `uk-store` (new table `song_ratings`), `uk-songbook` (route, pages), `uk-app` `songbook`, library page, details, layout | `RatingRounds`, `SongQuery`, `SongRatings`, `SongbookServerRating`, `SqliteSongRatingStore`, `PlaybackRules` | core, app | 812 + 518 |
| `740a0ea` **ported** Singing sessions and history | Every scored song is recorded; names for players; a panel with sessions, summary and charts; a Plays column; a card on the DJ's phone | `uk-core` (new `history/`, `PlayerConfig` gets a name), `uk-store` (three new tables), `uk-songbook`, `uk-app` (`desk`: names; recording after the score), a new panel with charts, library page | Five files in `History/`, `SqliteSingingHistoryStore`, `SongbookServerRating` | core, audio (names), app | 2,135 + 453 |
| `0583b71` **ported** Previews on phones | About 30 s from the chorus, made by ffmpeg and kept; lookups at YouTube are rationed | `uk-core` (`PreviewClip`, `PreviewClipCache`, `LookupAllowance`, `#PREVIEWSTART`), `uk-songbook` (clip maker, route, pages), `uk-media` (`YouTubeStreams`), `uk-app` `songbook` | `LookupAllowance`, `PreviewClip`, `PreviewClipCache`, `UltraStarParser`, `PreviewClipMaker`, `SongbookPreviewEndpoint`, `YouTubeStreams` | core, media | 1,254 + 696 |
| `d42387a` **FIX, ported** Singers heard on Linux | The monitor's output gets at least four blocks of buffer (46 ms). [See below](#d42387a-and-our-own-fix) | `uk-audio` `port_audio/backend.rs`, `stream.rs` | `SoundServerSink` | audio | 36 + 19 |
| `0573496` Full-screen QR code | A click on the code shows it on every display, with address and PIN | `@uk/game-view` (it draws the corner code), display windows, songbook panel; `uk-core` `SongbookCode` has what it shows | None | editor, app | 261 |
| `fcb6fd1` **ported** Difficulty per player | On the player's card and the DJ's phone; named on the score screen; the app-wide setting goes | `uk-core` (`PlayerConfig`, session, score message; `GameScreens::start` takes one difficulty today), `uk-store` documents, `uk-app` `desk` and `stage`, `uk-songbook`, `@uk/game-view`, settings page | `GameSession`, `Performance`, `PlayerDifficulty`, `SqliteSingingHistoryStore` | core, audio, editor, app | 151 + 106 |
| `5e5767e` **ported** fix: one rule for "sung to the end" | The history uses the rule of the ratings | `uk-core` `history/`: with `740a0ea` | `Performance` | core | 9 + 16 |
| `aa2fa15` **ported** fix: a skipped song counts what was sung | Jumping over notes means not sung to the end; the history leaves out what was skipped | `uk-core` session, rules, `history/`: with `e4ee706` and `740a0ea` | `Performance`, `PlaybackRules` | core | 23 + 42 |
| `0a3a20b` **FIX, ported** Microphones stay assigned | A receiver that drops out no longer unassigns its players or stops the song; it is used again when it is back | `uk-core` `players/mic_presence.rs`; `uk-audio` `mics/` (engine, device watch, ALSA's cards); `uk-app` `desk.rs` (`inputs_changed`, `mic_lost`) and `stage.rs`, which do it the old way | `AlsaCaptureCards`, `MicEngine`, `MicPresence` | audio, core | 464 + 285 |
| `2a4c8b7` **phones ported** Background music, whole songs on phones | As the uncommitted changes, plus the previews next to it, the allowance for lookups and a switch on every phone | `uk-media` (third channel), a music player nobody has yet, `uk-songbook`, `uk-app` `songbook` and `outputs`, a switch above the queue | `PlaybackRules`, `PhoneAudioSource` | core (phones), media and app (music) | 831 + 70 |
| `fa99370` fix: search box beside five filters | Closed filter boxes are at most 130 px wide | Only to check: our library page has a layout of its own | None | app | 21 |
| `9acbace` **ported** Songs on phones as tracks | Length and a slider to any place; byte ranges; constant bit rate. Replaced the endless stream we had | `uk-core` (`PhoneMp3`), `uk-songbook` (`phone_track.rs`, `song_streams.rs`, `ranges.rs`, server, pages), `uk-app` `songbook` | `PhoneMp3`, `PhoneAudioSource`, `PhoneTrack`, `SongbookAudioEndpoint` | core | 597 + 362 |
| `e55623a` **rule ported** fix: awake in single-screen mode | Until 30 minutes after the last activity | With `d277c45` | `PlaybackRules` | app | 66 + 16 |
| `c2d43ac` MIX above 100 % | Up to +30 dB, a limiter on the sum, a word when a microphone is scored but too quiet to hear | `uk-core` (`MixScale`, `QuietMicWatch`, player and DJ microphone), `uk-audio` `monitor/`, `dsp/`, `uk-app` `desk`, `uk-songbook`, the cards | `MonitorMixer`, `SoftLimiter`, `MixScale`, `QuietMicWatch` | audio, core, app | 293 + 226 |
| `f8a35a6` fix: MIX in whole dB | With `c2d43ac` | `uk-core` `MixScale`, the cards | None | audio | 3 |
| `ff2053f` **ported** Scores over time on the score screen | The last ten songs of each singer; a player who never sang no longer counts as 0 % | `uk-core` (`ScoreTrend`, `history/`, score message), `uk-store` (a column), `@uk/game-view`, the sessions panel | `Performance`, `ScoreLines`, `ScoreTrend`, `SessionSummary`, `SqliteSingingHistoryStore` | core, editor, app | 270 + 133 |

**Only two of the 21 are FIXes to what we have.** `aa2fa15` and `5e5767e` look like it, but skipping, ratings and the
history do not exist at `da8a41b`, so neither does their fault. Both FIXes are ported; they count whatever the owner decides.

The order, so that nothing is built twice:

1. `d42387a`, `0a3a20b` (audio): faults we had. **Done.**
2. What a round is: `9ce3c05`, `9ab3adf`, `e4ee706` with `aa2fa15`, `fcb6fd1`. **Done in the crates**; the player card, the
   keys and the line to drag are still to be built.
3. `c2d43ac` with `f8a35a6` (audio), before the pages for microphones. The rules are in `uk-core`.
4. Ratings and history: `1361cf4`, `740a0ea` with `5e5767e`, `ff2053f`. **Done in the crates**, with the import from DJ: from
   the owner's data came 1 session, 5 songs and 1 rating. The library's columns and the panels are the app's.
5. The phones: `9e55a26`, `0583b71`, `2a4c8b7`, `9acbace`, in one go, because each rewrites the pages. **Done**: `de767a5`
   (rules), `47587e4` (server, pages, what phones hear). To take them back, revert the second first; the app follows.
6. With the display windows: `d277c45` with `e55623a` (the rule is in `uk-core`, the calls to the system are the media
   thread's), `0573496`.

#### `d42387a` and our own fix

It is the same stall: PipeWire's ALSA plugin gets less buffer than it needs, the stream runs at a fraction of its speed and
the singers hear bursts. The audio thread found it on its own in spike S3 and cured it another way:

| | DJ | `uk-audio` |
|---|---|---|
| Cure | At least four blocks of buffer (46 ms), always | PipeWire is asked for short cycles (`use_short_pipewire_cycle`), and the stream keeps the driver's own short buffer; without that call, at least 50 ms |
| Singers hear themselves | Later | Sooner |
| A slow output is noticed | Yes: "output ran at N % speed" in the log | The same |

An output through the sound server gets at least two blocks (21–23 ms): the audio thread measured full speed with that at
cycles of 512 and 1024 frames, where a single block ran at 61 % with 1024. Where PipeWire does not take our short cycle, it
stays at 50 ms.

## `Core` → `crates/uk-core`

All files are ported. Where a file went is in [its table](../crates/uk-core/PORTING.md#files).

| C# | Here | State |
|---|---|---|
| `Abstractions/` `ISettingsStore`, `ISongRepository`, `ILoadFailureStore`, `IUsdbClient` | `settings.rs`, `songs/repository.rs`, `songs/usdb.rs` | ✔ |
| `Displays/` `DisplayConfig`, `DisplayId`, `SingleScreen`, `WindowPlacement` | `displays/` | ✔ |
| `Game/` `Difficulty`, `DuetVoices`, `GameSession`, `NoteLaneGeometry`, `PhraseRating`, `PitchMatching`, `PitchRingBuffer`, `PlayerScorer`, `Podium` | `game/` | ✔ `GameSession` and `PlayerScorer` as at `ff2053f`; from there also `LyricsHiding` (in place of `PlaybackMode`) and `LyricsMask` |
| `History/` (from `ff2053f`) | `history/` | ✔ |
| `Localization/` `Text`, `TextTable` | `localization/` | ✔ |
| `Playback/` `IGameClock`, `MeterScale`, `OutputPresence`, `PlaybackRules`, `PlaybackState`, `StageView` | `playback/` | ✔ |
| `Players/` `DjMicConfig`, `InputGainScale`, `MicActivity`, `MicPresence`, `MixScale`, `PlayerConfig`, `QuietMicWatch` | `players/` | ✔ |
| `Queue/` `Playlist`, `SavedParty` | `queue/` | ✔ The app uses a queue of its own (`party.rs`): entries have ids and singers |
| `Sidecars/YtDlpVersion` | `yt_dlp_version.rs` | ✔ |
| `Songbook/` `GuestRequests`, `LookupAllowance`, `PhoneMp3`, `PreviewClip`, `PreviewClipCache`, `RatingRounds`, `SongbookAddress`, `SongbookCatalog` | `songbook/` | ✔ |
| `Songs/` `LoadFailure`, `Song`, `SongCheck`, `SongFacets`, `SongMarks`, `SongPicture`, `SongQuery`, `SongRatings`, `SongSearch`, `SongSummary`, `SongValidator`, `SourceAvailability`, `UltraStarParser`, `UsdbCatalogEntry`, `UsdbTextFiles`, `ValueList`, `YouTubeId` | `songs/` | ✔ |
| `Timing/` `BeatMath`, `LatencyModel`, `OutputKind`, `SongTimeline` | `timing/` | ✔ and `SpeedRound` from `ff2053f` |
| `Updates/ReleaseNotes` | `updates.rs` | ✔ |

## `Infrastructure` → `uk-store`, `uk-usdb`, `uk-songbook`

| C# | Here | State |
|---|---|---|
| `AppPaths.cs` | `uk-store/app_paths.rs` | ✔ The folder is `UltimateKaraoke` |
| `Library/FileSystemExistence.cs` (with `SongNotesLoader`) | `uk-store/chart_file.rs` | ✔ |
| `Library/LocalFolderScanner.cs` | `uk-store/folder_scanner.rs` | ✔ and a watcher, which DJ does not have |
| `Library/SqliteSongRepository.cs`, `SqliteLoadFailureStore.cs`, `SqliteSingingHistoryStore.cs`, `SqliteSongRatingStore.cs` | `uk-store/database.rs`, `song_repository.rs`, `load_failure_store.rs`, `singing_history_store.rs`, `rating_store.rs` | ✔ |
| `Settings/JsonSettingsStore.cs`, `SettingsBackup.cs` | `uk-store/settings_store.rs`, `settings_backup.rs` | ✔ |
| `SidecarLocator.cs` | `uk-store/sidecar_locator.rs` | ✔ |
| `Songbook/CloudflareTunnel.cs` | `uk-songbook/tunnel.rs` | ✔ |
| `Songbook/ISongbookBackend.cs` | `uk-songbook/backend.rs` | ✔ |
| `Songbook/PhoneSongStreams.cs`, `PhoneTrack.cs`, `PreviewClipMaker.cs` | `uk-songbook/song_streams.rs`, `phone_track.rs`, `preview_clips.rs` | ✔ |
| `Songbook/SongbookServer.cs` | `uk-songbook/server.rs`, `catalog.rs` | ✔ |
| `Usdb/SqliteUsdbCatalog.cs` | `uk-store/usdb_catalog.rs` | ✔ |
| `Usdb/UsdbClient.cs`, `UsdbHtml.cs` | `uk-usdb/client.rs`, `html.rs` | ✔ |
| `YtDlpUpdater.cs` | `uk-youtube/updater.rs` | ✔ One real update on each system is still to be tried |

## `Audio` → `crates/uk-audio`

| C# | Here | State |
|---|---|---|
| `IAudioBackend.cs` | `backend.rs` | ✔ |
| `Dsp/SampleRing.cs`, `YinDetector.cs` | `dsp/` | ✔ |
| `Mics/MicEngine.cs`, `MicPipeline.cs` | `mics/` | ✔ The noise gate judges blocks of a fixed size, on purpose |
| `Monitor/LatencyTest.cs`, `MonitorMixer.cs`, `SyncClicks.cs` | `monitor/` | ✔ |
| `PortAudio/DeviceWatchdog.cs`, `PortAudioBackend.cs` | `port_audio/` | ✔ Windows and macOS written over; they compile, never run |

## `Media` → `crates/uk-media`

The media thread's. 91 tests; DJ's 52 are among them, but the one for `StreamRetry` and the one for `FrameBuffer`, whose classes are gone.

| C# | Here | State |
|---|---|---|
| `IMediaPlayer.cs`, `MediaTypes.cs` | `player.rs`, `types.rs` | ✔ |
| `MediaChannel.cs` | `channel.rs` | ✔ |
| `MediaPlan.cs` | `plan.rs` | ✔ |
| `MediaGameClock.cs`, `ClockFollower.cs` | `clock.rs`, `follower.rs` | ✔ |
| `FrameBuffer.cs`, `FrameBus.cs` | `frames.rs` | ✔ One pool that windows read without a copy |
| `MpvPlayer.cs`, `MpvPlayerFactory.cs` | `mpv/player.rs`, `mpv/stream.rs`, `mpv/mod.rs` | ✔ |
| `Native/CLocale.cs`, `LibMpv.cs`, `NativeLibraryLoader.cs` | `mpv/api.rs` | ✔ |
| `OutputKinds.cs` | `outputs.rs` | ✔ PipeWire before PulseAudio, on purpose (spike S1) |
| `PlaybackError.cs` | `playback_error.rs` | ✔ |
| `StreamRetry.cs` | `youtube/reader.rs` | ≠ YouTube is read in pieces; a refused address is looked up again in the middle of a song |
| `YouTubeStreams.cs` | `youtube/streams.rs`, `youtube/resolver.rs` | ✔ |
| `SystemDefaultOutput.cs` | `outputs.rs` | ◐ Linux; on Windows and macOS it is not read yet |

## `App/Services`

"App" is `apps/desktop/src-tauri/src`, `uk-app` is `crates/uk-app/src`.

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
| `SongbookService.cs` | `uk-songbook` (settings, start, link, texts, requests), `uk-app/songbook` (library, party, the DJ's phone) | ✔ core. The app has to wire it in: [how](../crates/uk-app/README.md#the-songbook) |
| `PhonePreviewService.cs` | `uk-app/songbook/phone_sounds.rs` | ✔ core |
| `SingingHistoryService.cs`, `SongRatingsService.cs` | `uk-app/history.rs`, `ratings.rs` | ✔ core. The app wires them in |
| `SongImages.cs` | App `details.rs` (`picture://`) | ✔ app. Pictures on this computer; see thumbnails |
| `SongMarksService.cs` | App `desktop.rs` | ✔ app |
| `SongResolver.cs` | App `loading.rs` | ✔ app |
| `SyncTestService.cs` | `uk-audio/monitor`, the flash in `@uk/game-view` | ◐ audio: calibration in `uk-app`; `GameScreens` sends `syncTest` |
| `ThumbnailService.cs` | `uk-youtube/thumbnails.rs` | ◐ core: written and tested; the app shows none of them yet |
| `UpdateService.cs` | – | ○ Phase 7: Tauri's updater |
| `UsdbService.cs`, `UsdbTextDownloader.cs`, `UsdbTextStore.cs` | `uk-usdb/service.rs`, `text_downloader.rs`, `text_store.rs`; app `usdb.rs` | ✔ core, app. No page yet |
| `YtDlpService.cs` | `uk-youtube/yt_dlp.rs`, `errors.rs` | ◐ core: written and tested; app: wiring and the settings page |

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
