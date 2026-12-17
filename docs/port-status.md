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

As of `b86adb3`, with the waiting time after wrong PINs. "On Linux" means: built, tested and run there, mostly in an invisible session and on virtual outputs. The
owner has not checked it by eye and ear yet.

| DJ's project | C# lines | State |
|---|--:|---|
| `Core` | 3,700 | ✔ all files and tests of `da8a41b`, and of `ff2053f` |
| `Infrastructure` | 1,700 | ✔ all files |
| `Audio` | 1,700 | ✔ all files, all tests. Windows and macOS: compiles, never run |
| `Media` | 3,000 | ✔ all files and tests. Windows and macOS: compiles, never run; macOS does not name its default output |
| `App/Services` | 6,000 | ✔ on Linux: playback from Load to the scores, the screen kept awake, outputs, microphones, background music, songbook, history, ratings, USDB, yt-dlp. The display windows are not carried over (owner, 2026-12-17, D18). Open: the updates |
| `App/ViewModels`, `Views`, `Controls` | 9,200 + XAML | ✔ on Linux: main window, library, details, all panels but Game Displays, Game Player, preview, queue and requests, the game view, sessions with charts. Open: [the list of screens](#screens-dialogs-menus-and-keys) |

**What is open** — the list to hand out. Nobody has any of it unless the last column says so. What single screens lack, in both
old apps, is in [the list of screens](#screens-dialogs-menus-and-keys), with who works on it.

| What | From | Where it can be done | Needs |
|---|---|---|---|
| Package for Linux: the app, PortAudio without assertions, libmpv, ffmpeg, yt-dlp, `qjs` | DJ's releases | **Linux, now** | Phase 7. `bundle` is off in `tauri.conf.json`; the engine's own package is built |
| Updates of the app | `UpdateService.cs` | Linux, now, against a server of our own; for real **each system** | Phase 7: signing keys and a place for releases, which are the owner's to decide |
| Video under the page | `VideoSurface` | **Windows, macOS** | `VideoLayer::attach` returns an error there, so songs play without a picture. [What to build and run first](../crates/uk-video-layer/README.md#what-to-build-and-run-first) |
| Everything else there: devices, WASAPI exclusive, the watchdog, the screen kept awake, the sidecars | `PortAudioBackend.cs`, `DeviceWatchdog.cs`, `ScreenAwakeService.cs` | **Windows, macOS, with hardware** | Written, passes `cargo check`, never linked or run |
| The default output by name on macOS | `SystemDefaultOutput.cs` | **macOS** (to run) | For "System default (Speakers)". Until then PortAudio's is used, as in DJ |
| Installers for Windows and macOS | DJ's releases | **Windows, macOS** | Phase 7, signing |
| The evening with real things: receivers that drop out, two dongles of one model, calibration and delay, the sound of the monitor and of `pipewire` on a sound card | – | **Linux, with hardware**, and the owner's eyes and ears | Nothing to build first |
| The sync test: do flash and click come together? Audio Output → **Test sync**: the game view comes up over the window and flashes once a second, with a click on the game speakers. Move LATENCY in the bar until both happen at the same moment; Esc or the button ends it. Do it once for each kind of game speaker (built-in, HDMI, Bluetooth) | DJ's test on its display windows; with a single screen DJ clicks and shows nothing | **Linux**, the owner's eyes and ears | Nothing to build first. The tests prove that the view comes, that the fader takes the keys and that Esc ends it, not that light and sound meet |
| Real phones (Safari, Chrome) on the Wi-Fi | `songbook.html`, `songbook-dj.html` | **Linux, with phones** | Tested with made-up phones only |

## Which state of Ultrastar DJ is the reference

**Decided (O3, the plan's D11; owner, 2026-12-17):** Ultrastar DJ at **`ff2053f`**, the branch
`bb/combined-test-copy-of-sprints-40-47-thr_9pcn3t4bqu`. All of it is followed, but for what the owner decided otherwise: two
languages (D14), how the songbook begins, and no public link for it (D12). How it came to that:

**Read from:** the checkout `~/Projekty/Ultrastar-DJ` on 2026-12-16, `main` at **`da8a41b`**, *with* its uncommitted
changes. They are one piece of work: background music between songs, and whole songs on the guests' phones in place of the
YouTube link.

| Uncommitted in DJ | In this repository |
|---|---|
| `Core/Playback/PlaybackRules.cs` (`CanPlayBackgroundMusic`) and its test | ✔ with the changes |
| `Infrastructure/Songbook/songbook.html`, `songbook-dj.html`, `phone.js` (new) | ✔ byte for byte, by now as at `ff2053f`, but without the public link, and both pages say how long to wait after wrong PINs |
| `Infrastructure/Songbook/SongbookServer.cs`, `ISongbookBackend.cs`, `PhoneAudioSource.cs` (new) and its tests | ✔ with the changes |
| `App/Services/SongbookService.cs` | ✔ with the changes |
| `App/Services/AppSettingsService.cs` (`DisableBackgroundMusic`) | ✔ with both switches, the phones' and the DJ's |
| The 13 language files (4 texts new, 3 gone) | ✔ English and Polish, with the changes; the other eleven are not carried over (owner, D14) |
| `Media/MediaChannel.cs` (the third channel) | ✔ in `uk-media` |
| `App/Services/OutputsService.cs` (background music at half the game's volume), `MediaService.cs`, `BackgroundMusicService.cs` (new), `DjWindowViewModel.cs`, `DjWindow.axaml`, `App.axaml.cs` | ✔ `uk-app` `outputs.rs`, `playback/music.rs` |

**Much more than that:** DJ has finished work on another branch that is not on `main`:
`bb/combined-test-copy-of-sprints-40-47-thr_9pcn3t4bqu`, at **`ff2053f`** (2026-12-16, all committed), 21 commits and
+14,800 lines ahead of `da8a41b`. Its background music is the same work as the uncommitted changes above, later and on top
of the rest. What it brings is below; what is marked **ported** is in the crates, each feature in commits of its own.

### What `da8a41b..ff2053f` would bring

Oldest first. **Lines** are C#, XAML and pages added, and tests added; docs and the 13 language files are not counted.
**Port the state at `ff2053f`, feature by feature, not commit by commit:** later commits rewrite earlier ones.

| | |
|---|---|
| **FIX** | Repairs something we have ported, so our code has the fault now |
| fix | Repairs something that only exists in this branch: part of porting that feature |

| Commit | What it changes | Lands in | Tests with it | Who | Lines |
|---|---|---|---|---|--:|
| `9ce3c05` **ported** Hiding lyrics, speed round as a switch | One level 0–5 replaces No lyrics, First word and Word blackout; the speed round can be combined with it. `PlaybackMode` goes; the DJ's phone sends `lyricsHiding` and `isSpeedRound` | `uk-core` `game/`, `screens/` (the message to the game view), `@uk/game-view` (lyrics), `uk-songbook` (phone, commands), `uk-app` `stage`, page: player card | `LyricsMaskTests` | core, editor (game-view), audio (`stage`), app | 302 + 142 |
| `9ab3adf` **ported** Speed round 0.75×–1.5× | Other ramps, slow at first; 3-2-1 before each drop | `uk-core` `timing/` and `screens/game_screens.rs` (has the old 1×–2× ramps), `@uk/game-view`, player card | `SpeedRoundTests` | core, editor, app | 196 + 191 |
| `e4ee706` **ported** Skip forward | +10 s, "Skip to lyrics", dragging the progress line, keys, phone. Skipped notes count neither as missed nor in the maximum | `uk-core` scorer, session, rules, `GameScreens::jump` (it has the old rule); `uk-media` (one seek for all streams), `uk-app` `stage`, `uk-songbook`, player card, shortcuts | `GameSession`, `PlayerScorer`, `PlaybackRules`, `MediaChannel`, `MediaGameClock` | core, media, audio, app | 494 + 363 |
| `d277c45` **ported** Screens stay awake | While a song runs or the game view is up, and until 30 minutes after the last activity. Windows, macOS and D-Bus calls | The rule in `uk-core`; the calls in the app or a small crate (new dependency on Linux: D-Bus) | `LinuxIdleInhibitor`, `ScreenWakeLock`, `PlaybackRules` | app | 533 + 148 |
| `9e55a26` **ported** Requests without limit, search by field | No more "3 open requests"; search in title, artist or both, desktop and phones; one shared script for both pages | `uk-core` `songbook/guest_requests.rs`, `songs/song_search.rs`, `song_query.rs`; `uk-songbook` pages; library page | `GuestRequests`, `SongFacets`, `SongSearch` | core, app | 278 + 74 |
| `1361cf4` **ported** Ratings from phones | Two rows of stars after a song was sung through; three library columns; in song details | `uk-core` (`RatingRounds`, `SongRatings`, sorting), `uk-store` (new table `song_ratings`), `uk-songbook` (route, pages), `uk-app` `songbook`, library page, details, layout | `RatingRounds`, `SongQuery`, `SongRatings`, `SongbookServerRating`, `SqliteSongRatingStore`, `PlaybackRules` | core, app | 812 + 518 |
| `740a0ea` **ported** Singing sessions and history | Every scored song is recorded; names for players; a panel with sessions, summary and charts; a Plays column; a card on the DJ's phone | `uk-core` (new `history/`, `PlayerConfig` gets a name), `uk-store` (three new tables), `uk-songbook`, `uk-app` (`desk`: names; recording after the score), a new panel with charts, library page | Five files in `History/`, `SqliteSingingHistoryStore`, `SongbookServerRating` | core, audio (names), app | 2,135 + 453 |
| `0583b71` **ported** Previews on phones | About 30 s from the chorus, made by ffmpeg and kept; lookups at YouTube are rationed | `uk-core` (`PreviewClip`, `PreviewClipCache`, `LookupAllowance`, `#PREVIEWSTART`), `uk-songbook` (clip maker, route, pages), `uk-media` (`YouTubeStreams`), `uk-app` `songbook` | `LookupAllowance`, `PreviewClip`, `PreviewClipCache`, `UltraStarParser`, `PreviewClipMaker`, `SongbookPreviewEndpoint`, `YouTubeStreams` | core, media | 1,254 + 696 |
| `d42387a` **FIX, ported** Singers heard on Linux | The monitor's output gets at least four blocks of buffer (46 ms). [See below](#d42387a-and-our-own-fix) | `uk-audio` `port_audio/backend.rs`, `stream.rs` | `SoundServerSink` | audio | 36 + 19 |
| `0573496` **ported** Full-screen QR code | A click on the code shows it over the whole window, with address and PIN | `@uk/game-view` (it draws the corner code), songbook panel; `uk-core` `SongbookCode` has what it shows | None | editor, app | 261 |
| `fcb6fd1` **ported** Difficulty per player | On the player's card and the DJ's phone; named on the score screen; the app-wide setting goes | `uk-core` (`PlayerConfig`, session, score message; `GameScreens::start` takes one difficulty today), `uk-store` documents, `uk-app` `desk` and `stage`, `uk-songbook`, `@uk/game-view`, settings page | `GameSession`, `Performance`, `PlayerDifficulty`, `SqliteSingingHistoryStore` | core, audio, editor, app | 151 + 106 |
| `5e5767e` **ported** fix: one rule for "sung to the end" | The history uses the rule of the ratings | `uk-core` `history/`: with `740a0ea` | `Performance` | core | 9 + 16 |
| `aa2fa15` **ported** fix: a skipped song counts what was sung | Jumping over notes means not sung to the end; the history leaves out what was skipped | `uk-core` session, rules, `history/`: with `e4ee706` and `740a0ea` | `Performance`, `PlaybackRules` | core | 23 + 42 |
| `0a3a20b` **FIX, ported** Microphones stay assigned | A receiver that drops out no longer unassigns its players or stops the song; it is used again when it is back | `uk-core` `players/mic_presence.rs`; `uk-audio` `mics/` (engine, device watch, ALSA's cards); `uk-app` `desk.rs` (`inputs_changed`, `mic_lost`) and `stage.rs`, which do it the old way | `AlsaCaptureCards`, `MicEngine`, `MicPresence` | audio, core | 464 + 285 |
| `2a4c8b7` **ported, but the DJ's switch** Background music, whole songs on phones | As the uncommitted changes, plus the previews next to it, the allowance for lookups and a switch on every phone | `uk-media` (third channel), a music player nobody has yet, `uk-songbook`, `uk-app` `songbook` and `outputs`, a switch above the queue | `PlaybackRules`, `PhoneAudioSource` | core (phones), media and app (music) | 831 + 70 |
| `fa99370` fix: search box beside five filters | Closed filter boxes are at most 130 px wide | Only to check: our library page has a layout of its own | None | app | 21 |
| `9acbace` **ported** Songs on phones as tracks | Length and a slider to any place; byte ranges; constant bit rate. Replaced the endless stream we had | `uk-core` (`PhoneMp3`), `uk-songbook` (`phone_track.rs`, `song_streams.rs`, `ranges.rs`, server, pages), `uk-app` `songbook` | `PhoneMp3`, `PhoneAudioSource`, `PhoneTrack`, `SongbookAudioEndpoint` | core | 597 + 362 |
| `e55623a` **ported** fix: awake in single-screen mode | Until 30 minutes after the last activity: here always, as there is one window | With `d277c45` | `PlaybackRules` | app | 66 + 16 |
| `c2d43ac` **ported** MIX above 100 % | Up to +30 dB, a limiter on the sum, a word when a microphone is scored but too quiet to hear | `uk-core` (`MixScale`, `QuietMicWatch`, player and DJ microphone), `uk-audio` `monitor/`, `dsp/`, `uk-app` `desk`, `uk-songbook`, the cards | `MonitorMixer`, `SoftLimiter`, `MixScale`, `QuietMicWatch` | audio, core, app | 293 + 226 |
| `f8a35a6` **ported** fix: MIX in whole dB | With `c2d43ac` | `uk-core` `MixScale`, the cards | None | audio | 3 |
| `ff2053f` **ported** Scores over time on the score screen | The last ten songs of each singer; a player who never sang no longer counts as 0 % | `uk-core` (`ScoreTrend`, `history/`, score message), `uk-store` (a column), `@uk/game-view`, the sessions panel | `Performance`, `ScoreLines`, `ScoreTrend`, `SessionSummary`, `SqliteSingingHistoryStore` | core, editor, app | 270 + 133 |

**Only two of the 21 are FIXes to what we have.** `aa2fa15` and `5e5767e` look like it, but skipping, ratings and the
history do not exist at `da8a41b`, so neither does their fault. Both FIXes are ported; they count whatever the owner decides.

The order, so that nothing is built twice:

1. `d42387a`, `0a3a20b` (audio): faults we had. **Done.**
2. What a round is: `9ce3c05`, `9ab3adf`, `e4ee706` with `aa2fa15`, `fcb6fd1`. **Done**, with the player card and
   the keys.
3. `c2d43ac` with `f8a35a6` (audio), before the pages for microphones. **Done.**
4. Ratings and history: `1361cf4`, `740a0ea` with `5e5767e`, `ff2053f`. **Done**, with the library's columns, the panel and
   the import from DJ (what came of the owner's data is [below](#the-owners-data)).
5. The phones: `9e55a26`, `0583b71`, `2a4c8b7`, `9acbace`, in one go, because each rewrites the pages. **Done**: `de767a5`
   (rules), `47587e4` (server, pages, what phones hear). To take them back, revert the second first; the app follows.
6. With the game view: `d277c45` with `e55623a`, `0573496`. **Done**; on Windows and macOS not run.

#### The owner's data

The import was run on a copy of the owner's DJ folder, and what the history and the ratings then answer was compared with what
DJ has (`DJ_DATA=… cargo test -p uk-app real_dj_data -- --nocapture`). Everything arrives:

| In DJ | Here |
|---|---|
| 1 session with 4 songs, ended | The panel lists it with 4 songs, its summary has all 4 and the best score |
| 1 song outside the session | In the library's plays |
| Those 5 songs | 4 plays on 4 library songs, 3 in the charts. By DJ's rules: one was stopped before half way, in one nobody sang |
| 1 rating | On its library song: 4 stars, and 5 for accuracy |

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
| `Displays/WindowPlacement` | `window_placement.rs` | ✔ |
| `Displays/` `DisplayConfig`, `DisplayId`, `SingleScreen` | – | ≠ The display windows are not carried over (owner, 2026-12-17, D18); git has them whole in `21eb4ab` |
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
| `Library/FileSystemExistence.cs` (with `SongNotesLoader`) | `uk-store/chart_file.rs` | ✔ Different on purpose: a file whose name differs from the chart's only in case is found on Linux too. DJ finds it on Windows and macOS only; 16 of the owner's charts name their sound so |
| `Library/LocalFolderScanner.cs` | `uk-store/folder_scanner.rs` | ✔ and a watcher, which DJ does not have |
| `Library/SqliteSongRepository.cs`, `SqliteLoadFailureStore.cs`, `SqliteSingingHistoryStore.cs`, `SqliteSongRatingStore.cs` | `uk-store/database.rs`, `song_repository.rs`, `load_failure_store.rs`, `singing_history_store.rs`, `rating_store.rs` | ✔ |
| `Settings/JsonSettingsStore.cs`, `SettingsBackup.cs` | `uk-store/settings_store.rs`, `settings_backup.rs` | ✔ |
| `SidecarLocator.cs` | `uk-store/sidecar_locator.rs` | ✔ |
| `Songbook/CloudflareTunnel.cs` | – | ≠ The public link is not carried over (owner, 2026-12-17, D12) |
| `Songbook/ISongbookBackend.cs` | `uk-songbook/backend.rs` | ✔ |
| `Songbook/PhoneSongStreams.cs`, `PhoneTrack.cs`, `PreviewClipMaker.cs` | `uk-songbook/song_streams.rs`, `phone_track.rs`, `preview_clips.rs` | ✔ |
| `Songbook/SongbookServer.cs` | `uk-songbook/server.rs`, `catalog.rs` | ✔ The DJ's page is guarded like the guests', as in DJ (owner, 2026-12-17, D19). New: an address that sends wrong PINs has to wait (`wrong_pins.rs`) |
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

The media thread's. 124 tests; DJ's 52 are among them, but the one for `StreamRetry` and the one for `FrameBuffer`, whose classes are gone.

| C# | Here | State |
|---|---|---|
| `IMediaPlayer.cs`, `MediaTypes.cs` | `player.rs`, `types.rs` | ✔ |
| `MediaChannel.cs` | `channel.rs` | ✔ Different on purpose: the vocals and the instrumental of a song are played by one player that mixes both files, in step to the sample. DJ uses two players and lets them drift up to 50 ms apart. A moved fader is heard after about 0.2 s, without a gap or a click, and the song's level meter shows the mix after the faders, not the vocals alone |
| `MediaPlan.cs` | `plan.rs` | ✔ |
| `MediaGameClock.cs`, `ClockFollower.cs` | `clock.rs`, `follower.rs` | ✔ |
| `FrameBuffer.cs`, `FrameBus.cs` | `frames.rs` | ✔ One pool that windows read without a copy |
| `MpvPlayer.cs`, `MpvPlayerFactory.cs` | `mpv/player.rs`, `mpv/stream.rs`, `mpv/mod.rs`, `sound_position.rs` | ✔ Different on purpose: a song whose video is also its sound (only YouTube, or only a local video) keeps time by the sound (`audio-pts`, D20). DJ reads the picture's `time-pos`, 33 to 42 ms ahead of what is heard. A `#GAP` set by ear in DJ for such a song is about 35 ms late here. Songs with their own sound file are the same as in DJ |
| `Native/CLocale.cs`, `LibMpv.cs`, `NativeLibraryLoader.cs` | `mpv/api.rs` | ✔ |
| `OutputKinds.cs` | `outputs.rs` | ✔ PipeWire before PulseAudio, on purpose (spike S1) |
| `PlaybackError.cs` | `playback_error.rs` | ✔ |
| `StreamRetry.cs` | `youtube/reader.rs` | ≠ YouTube is read in pieces; a refused address is looked up again in the middle of a song |
| `YouTubeStreams.cs` | `youtube/streams.rs`, `youtube/resolver.rs` | ✔ |
| `SystemDefaultOutput.cs` | `outputs.rs`, `windows.rs` | ◐ Linux; Windows written, never run; macOS does not have it |

## `App/Services`

"App" is `apps/desktop/src-tauri/src`, `uk-app` is `crates/uk-app/src`.

| C# | Here | State |
|---|---|---|
| `AppSettingsService.cs` | `uk-store/documents.rs`, app `desktop.rs` | ✔ No difficulty for everybody (D13): `uk-store` gives a saved one to the players who have none |
| `AudioInputService.cs` | `uk-audio/mics/device_watch.rs`, `uk-app/desk.rs` | ✔ |
| `BackgroundMusicService.cs` | `uk-app/playback/music.rs` | ✔ with the switch in the DJ's window |
| `ConnectivityService.cs` | App `usdb.rs` | ✔ app. One address is asked; DJ also listens to the system's network events |
| `DisplayService.cs`, `IDisplayService.cs` | App `game/` (`rules.rs`: when the game view is up) | ≠ One window: DJ's single-screen mode is how the app always works. The display windows are not carried over (owner, 2026-12-17, D18) |
| `DjMicService.cs` | `uk-app/desk/dj_mic.rs` | ✔ |
| `FileReveal.cs` | App `commands.rs`, `system.rs` | ≠ Tauri's opener |
| `LibraryService.cs` | `uk-store/library.rs` | ✔ |
| `LoadFailureService.cs` | App `loading.rs` (`Failures`) | ✔ app |
| `MediaService.cs` | `uk-app/playback/media.rs`, app `sound.rs` | ✔ |
| `NotificationService.cs` | App `desktop.rs` (`Notice`), page `ui/toasts.tsx` | ✔ A guest's request is a notice, too |
| `OutputsService.cs` | `uk-app/outputs.rs`, `desk.rs` | ✔ Different on purpose: when an output disappears, DJ overwrites the saved choice with the speaker the system plays on then. Here the choice stays saved, also across a restart, and the stand-in is held in memory only. Only the output in use counts: other speakers coming or going move no sound and stop no song. The sound server's placeholder (`auto_null`) is never offered and never stands in: with no real speaker the channel is silent. When the chosen output comes back after silence, it plays again; after a stand-in, the DJ chooses it again as in DJ. Going back by itself between songs is not built: it waits for the owner (2026-12-17). A LATENCY set before the first look at the speakers is kept for the speaker it was set on |
| `PlaybackService.cs` | `uk-app/stage.rs`, `playback/`, `uk-core/screens/`; app `stage.rs`, `loading.rs`, `player.rs` | ✔ A local and a YouTube song ran from Load to the scores. Different on purpose: a song with both `#VOCALS` and `#INSTRUMENTAL` starts with both faders at 1, the song as it was recorded. DJ starts the instrumental at 0, so the first song of a run had no music. The mix still carries over from song to song and is not saved |
| `PlayersService.cs` | `uk-app/desk.rs`; app `party.rs` (who sings) | ✔ |
| `ScreenAwakeService.cs` (from `ff2053f`) | `uk-core` `playback/`, app `game/awake.rs` | ✔ Windows and macOS: never run |
| `SongbookService.cs` | `uk-songbook` (settings, start, link, texts, requests), `uk-app/songbook` (library, party, the DJ's phone), app `songbook.rs` | ✔ [How it is wired](../crates/uk-app/README.md#the-songbook) |
| `PhonePreviewService.cs` | `uk-app/songbook/phone_sounds.rs` | ✔ core |
| `SingingHistoryService.cs`, `SongRatingsService.cs` | `uk-app/history.rs`, `ratings.rs`, app `history.rs` | ✔ |
| `SongImages.cs` | App `details.rs` (`picture://`) | ✔ app. Pictures on this computer; see thumbnails |
| `SongMarksService.cs` | App `desktop.rs` | ✔ app |
| `SongResolver.cs` | App `loading.rs` | ✔ app |
| `SyncTestService.cs` | `uk-audio/monitor`, `uk-app/desk.rs`, the flash in `@uk/game-view` | ✔ |
| `ThumbnailService.cs` | `uk-youtube/thumbnails.rs`, app `youtube.rs` | ✔ |
| `UpdateService.cs` | – | ○ Phase 7: Tauri's updater |
| `UsdbService.cs`, `UsdbTextDownloader.cs`, `UsdbTextStore.cs` | `uk-usdb/service.rs`, `text_downloader.rs`, `text_store.rs`; app `usdb.rs`, page `panels/usdb.tsx` | ✔ |
| `YtDlpService.cs` | `uk-youtube/yt_dlp.rs`, `errors.rs`; app `youtube.rs`, page `panels/youtube.tsx` | ✔ |

## The screens: `App/ViewModels`, `Views`, `Controls`

Here nothing is ported line by line: the pages are new (Solid), DJ says what they do. "Page" is `apps/desktop/src`.

| Screen | C# | Here | State |
|---|---|---|---|
| Main window: panels, keys, modes | `DjWindowViewModel`, `DjWindow`, `ShortcutList`, `Localization/Shortcuts`, `WindowMemory`, `SidebarPanelConverters` | Page `app.tsx`, `shortcuts.ts`, `panels/shortcuts.tsx`, `game/game-layer.tsx`; app `placement.rs` | ✔ app |
| Library table, search, filters | `LibraryViewModel`, `LibraryView`, `FacetConverters`, `Library/LibraryColumn`, `LibraryTableLayout` | Page `library/`; app `library_view.rs` | ✔ app |
| Song details | `SongDetailsViewModel`, `SongDetailsView` | Page `library/details.tsx`; app `details.rs` | ✔ app |
| Layout panel | `LayoutPanelViewModel` | Page `panels/layout.tsx` | ✔ app |
| Song Sources | `SourcesPanelViewModel` | Page `panels/sources.tsx`, `panels/usdb.tsx`; app `usdb_commands.rs` | ✔ app |
| Settings | `SettingsPanelViewModel` | Page `panels/settings.tsx`, `panels/youtube.tsx`; app `system.rs` | ✔ app. macOS's crash reports: never run |
| About | `AboutWindow` | Page `panels/about.tsx` | ✔ app, with "What's new" |
| Game Player card, the bar over the game | `NowPlayingViewModel`, `NowPlayingView`, `Controls/MeterFader`, `SeekStrip`, `Spinner`, `VideoSurface`, `LevelMeter` | `@uk/dj-panels` `GamePlayer`, `GameBar`; page `sound/player.tsx`; app `player.rs` | ✔ |
| Who sings a duet | `DuetSingersViewModel`, `Controls/ToggleRadioButton` | Page `party/who.tsx`; app `party.rs` | ✔ app |
| Queue and requests | `QueueViewModel`, `QueueView` | Page `party/panel.tsx`; app `party.rs` | ✔ app |
| Preview player, DJ mic | `PreviewViewModel`, `PreviewView`, `DjMicViewModel` | `@uk/dj-panels` `PreviewPlayer`; page `sound/` | ✔ |
| Audio Input (players, mic test) | `PlayersPanelViewModel`, `PlayerConverters`, `Controls/Fader` | `@uk/dj-panels` `AudioInput`; page `panels/audio-input.tsx` | ✔ |
| Audio Output (devices, latency, test sync, calibration) | `AudioOutputPanelViewModel` | `@uk/dj-panels` `AudioOutput`; page `panels/audio-output.tsx` | ✔ While another output stands in for the chosen one, or none does, a line says so until it is over ("LG TV is not connected: Laptop plays until it is back"), and the list shows what plays. DJ only had the notice. The line is shown once the packages thread has built it on the data of 8131f9c |
| Game Displays | `DisplaysPanelViewModel`, `Controls/ScreensPicture` | – | ≠ Not carried over (owner, 2026-12-17, D18) |
| Songbook panel, the code full screen | `SongbookPanelViewModel`, `QrFullScreenView` | `@uk/dj-panels` `Songbook`; page `panels/songbook.tsx` | ✔ |
| Singing sessions, summary, charts | `SessionsPanelViewModel`, `SessionSummaryViewModel`, `ScoreChartsViewModel`, `Controls/ScoreChart`, `TrendLine` | `@uk/dj-panels` `Sessions`; page `panels/sessions.tsx` | ✔ |
| The singers' screen, over the DJ's window | `BeamerViewModel`, `BeamerWindow`, `DisplayView`, `Controls/GameOverlayControl`, `StarShower`, `SyncFlash`, `QrCode`, `Game/GameScene`, `ScoreEffects`, `NoteBarStyle` | `uk-core/screens/`, `@uk/game-view`; page `game/` | ✔ Nobody has looked at it yet but the checks |

Not ported, because the web view or Solid does it: `ViewLocator`, `ViewModelBase`, `BoolConverters`,
`PlaceholderPanelViewModel`, `Controls/FitWidestItem`, `GrabCursors`, `Icon`. `Localization/T`, `Translations` and
`BuildInfo` are the app's `texts.rs` and the page's `texts.ts`.

| Diagnostics | State |
|---|---|
| `MemoryLog.cs`, `UiHangLog.cs`, the log of `App.axaml.cs` | ✔ `uk-app` `diagnostics/`, app `diagnostics.rs`, page `fault.tsx` |
| `Game/FrameMonitor.cs` | ✔ `@uk/game-view` `frame-monitor.ts` counts, page `sound/stutter.ts` tells, Settings has "Reduce effects" |
| `SoakTest.cs` | ✔ the app's `--check`, `apps/desktop/tools/soak-check.sh` |
| `TranslationEditor.cs` | ≠ Not carried over (owner, D14) |
| `UiInspector.cs` | ≠ The web view has an inspector |

## Screens, dialogs, menus and keys

Ultrastar DJ at `ff2053f` (its views, `docs/04-ui.md`) and the Creator Tool's Svelte app without its editor, against the
working tree of 2026-12-17. Made by reading code: every view and component, its texts and key handlers, and a script that
lists DJ's text keys nothing here uses. The apps were not clicked through side by side, so looks are not covered.
**There** = has it. **Different** = there, or left out, on purpose. **Missing** = not there, no decision found.
A number in brackets is the place in the list of missing ones, at the end.

### Ultrastar DJ's screens

| Screen or part | State | What differs |
|---|---|---|
| Window: opens where it was | There | |
| Window: content up to the top edge, app icon in the corner | Different | The system's own title bar |
| macOS app menu (About, Keyboard Shortcuts…) | Missing (12) | |
| About window (version, project page) | There | With "What's new", in both languages. No link to a project page: there is none yet |
| First start: language screen | There | A choice of two, English and Polish (D14) |
| Update notice, "What's new", Update now | Missing (9) | The check is the plan's Phase 7. "What's new" is in About |
| "Something went wrong" (copy details, open log folder) | There | Also when the page does not answer any more |
| Sidebar: player, six panels, sessions, Settings; green while live; three locked during a song | There | |
| Sidebar: displays icon orange in single-screen mode | Different | No Game Displays, so no icon (D18) |
| Library: search with scope, filters, rating, columns, sorting, widths, status bar | There | |
| Song menu (right-click, ⋮) | There | More: who sings, edit, make again |
| Song details | Different | Draft stands beside the title, not in a Status line. More: kept versions |
| Layout panel | There | |
| Song Sources, folders | There | |
| Song Sources, USDB: login, sync, texts offline | There | |
| Audio Output: devices, test sync, lyrics ahead | There | |
| Audio Input: players, microphones, MIX, calibration, DJ microphone | There | |
| Game Displays, display windows, the choice of single-screen mode | Different | Not carried over (owner, 2026-12-17, D18): the app has one window |
| The game over the DJ's window, QR code full screen, score screen with the trend | There | Loaded again during the scores, the view shows them again |
| Songbook panel | There | A new install starts it with the app. DJ's public link is not carried over (owner, 2026-12-17, D12) |
| Sessions panel, summary, charts | There | |
| Settings: language, theme, tooltips, note bar, grid lines, effects, yt-dlp, logs, backup | There | macOS's crash reports: never run |
| Settings: difficulty for the whole app | Different | Only per player, as in DJ (owner, D13) |
| Settings: take over from Ultrastar DJ, projects of the Creator Tool | Different | New here |
| Backup restored: notice after the restart | There | |
| Preview player | There | |
| Background music: switch and title above the queue | There | |
| Queue, requests | There | More: players for each song |
| Game Player card | There | No status line, as in DJ, which hides its own on purpose (`NowPlayingView.axaml`) |
| Who sings (duet) | Different | One dialog for solo and duet, each click counts at once. No sections per display |
| Who sings: "Only one player is set up" | Different | It says that this player sings both voices |
| Blacklisted song: load anyway? | There | |
| Song cannot be played: reasons, details, copy | There | |
| Toasts | There | |
| Toast "microphones not calibrated" with [Calibrate] | There | |
| Toast "The displays stuttered" with [Open Settings] | There | "The game stuttered" here. The switch is in Settings |
| Shortcuts overview | There | |
| Phone pages, guest and DJ | There | |
| Developer tools (UI inspector, translation editor, test toasts) | Different | The web view's own tools; the translation editor is not carried over (owner, D14); a test compares the two languages |

**Keys.** All of DJ's are there: `/`, Ctrl+F, ↓ and Enter and Esc in the search; ↑ ↓, Enter, L, Q, I, H; G; Space;
Ctrl+P, E, S, G, ↑, ↓, →, Shift+→; Shift+↑, ↓, Q, L; 1–4, 6, 7; Esc; ?. Over the game: Space, Esc, ↑, ↓, →, Shift+→. Different: no 5 (Game Displays) and no
keys of a display window (F, double-click); Page Up, Page Down, Home and End also move in the list; in
Creator mode the open editor has the keys.

### Creator Tool, without the editor

| Screen or part | State | What differs |
|---|---|---|
| Start screen while the engine starts, with seconds | Different | The app is usable at once; the engine starts when the Creator is opened, its state is in the panel |
| An engine of another version is running | Different | It is replaced without asking |
| Setup: models, sizes, licences | There | "Continue without models" is "Later" |
| Home: Create New Song | Different | Add songs: files, folders, links, search, all into the queue |
| Home: open a `.txt` with audio chosen by hand | There | A window of `@uk/creator-panels` |
| Home: Recent Sessions (open, tags, Draft) | Different | The library is the list: filters Drafts, In queue, Needs attention |
| Home: delete a session | There | In Storage |
| Song library table | Different | The app's own library |
| YouTube search | There | With watching and hearing a result before it is chosen |
| "Already in your songs" | There | As "In your library: make again" |
| Queue: list, percentage, pause, take out, log | There | The log is in "Fix and retry" |
| Retry from a step | Different | "Fix and retry": the reason, the settings that help, several songs at once |
| Step 1: full mix, better separation | Different | Queue and advanced settings |
| Step 1: own vocals file | There | A window of `@uk/creator-panels` |
| "Which song is this?" | Different | Asked only when the names are missing |
| Step 2: pasted lyrics, Whisper, subtitles, two languages | There | Advanced settings and "Fix and retry" |
| Step 2: LRCLIB's versions to choose from | There | A window of `@uk/creator-panels` |
| Step 2: two texts side by side, colours | Different | No comparing before the song is made; the text is edited after it |
| Step 2: empty UltraStar file, to write notes by hand | There | A window of `@uk/creator-panels` |
| Step 3: progress | There | In the panel |
| Step 3: timing compared with a reference | Different | A developers' tool |
| Settings: Songs folder | Different | Chosen in "Add songs" |
| Settings: video quality (360p–1080p), MP3 or Ogg | There | A window of `@uk/creator-panels` |
| Settings: USDB account of the engine | There | A window of `@uk/creator-panels` |
| Storage manager: sessions, leftovers, models, sizes | There | A window of `@uk/creator-panels` |
| Update dialog | Missing (9) | The same as DJ's |
| Files of a song, artwork, tags, backups, duet, help | There | In the editor |
| Unexpected error | There | The same as DJ's |

Keys outside its editor were only Enter and Esc in fields and dialogs: there.

### The missing ones, by how much the owner would notice

The numbers are those of the list of 2026-12-17, so that older messages stay right. Done since: 1, 6, 7, 8, 10, 13, 14, 15 and
About of 12 (`d331f55`), and 2 to 5 (`27c8594`). Taken off: 11, the Game Player's status line, which DJ hides on purpose.

Open:

- 9: The update notice, with Phase 7.
- 12: The macOS app menu, which needs a Mac to be seen.
