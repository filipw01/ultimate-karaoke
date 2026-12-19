# @uk/sofa: the settings window

The settings window of the sofa design: `docs/ui/tv-settings.html`, rules 4 and 5 of `docs/ui/README.md`.

- The window covers almost the whole screen over a dimmed ground.
- Its pages are listed on the left. Close and Esc close it.
- All eleven pages are built. Making songs includes a Visible tools tab.

It is built like `@uk/dj-panels`. The window keeps nothing: it shows the views it is given and calls the host.

- What it takes from dj-panels rather than writing again: the audio host types, `createSetting`/`useRun` (a value on its way to the core), the dropdown, the meter scale, the note text, the fader's range arithmetic, and the MIX knob's scale.
- dj-panels stays as it is until S6.

## Run it

| What | How |
|---|---|
| Tests (light) | `npm test` (slider logic, texts) |
| Types | `npx tsc --noEmit -p . && npx tsc --noEmit -p tsconfig.test.json` |
| Browser tests (heavy) | `tools/heavy.sh npm run test:browser`. Needs a Chromium; it is skipped without one (`CHROMIUM=<path>`). |
| Demo (heavy) | `tools/heavy.sh npx vite build --config demo/vite.config.ts` writes `local/demo.html`, which opens without a server. |

The demo takes these parameters:

- `?page=` accepts `microphones`, `sound`, `game`, `phones`, `video`, `songs`, `making`, `online`, `language`, `shortcuts` or `log`.
- `?lang=pl`: Polish.
- `?still`: keep the meters at the drawing's moment.
- `?calls`: show what the window asked the pretend core.

## The slider (rule 5)

There is one control for every value: `Slider` in `src/ui/slider.tsx`. Its arithmetic is in `src/slider.ts`.

- **Steps:** a small − at its start and a small + at its end take single steps. They are off at the limits, and they take no focus.
- **Value:** written in small type beside it, or above it where room is tight (`valueAt="above"`, as in the table). Nothing is typed.
- **Pointer, as dj-panels' fader:** only the knob moves, and it stays where it was taken. A double click puts it back to the setting's reset value.
- **Keys:** the arrows take one step, Page Up and Page Down take ten, and Home and End go to the ends.
- **Scales:** each setting has its own steps and unit. All of them are in `src/slider.ts`.

| Setting | Range | Step | Written |
|---|---|---|---|
| GAIN | −40 … +20 dB | 0.5 dB | `+6.0 dB` |
| GATE | −70 … −20 dB | 1 dB | `−42 dB` |
| MIX | 0 … 100 %, then up to +30 dB | 1 % up to 100 %, then 0.5 dB | `55 %`, `+12 dB` |
| Delay of a microphone | 0 … 500 ms | 1 ms | `38 ms`, estimated `~45 ms` |
| LATENCY | 0 … 800 ms, on a bent track | 5 ms | `120 ms` |
| Volumes | 0 … 100 % | 1 % | `70 %` and `−9.3 dB` beside it (the players' volumes are cubic) |

## Host interfaces (`src/settings-host.ts`)

They are close to dj-panels' `AudioInputHost` and `AudioOutputHost`: the same commands where they exist. The window takes these interfaces:

- `MicrophonesHost` with `MicrophonesView`
- `SoundHost` with `SoundView`
- `RoomPanels` groups view and host pairs for the other pages. Phones reuses the Songbook contract.
- `SettingsWindowHost`, which has only `close()`

The host supplies localized choices and status messages, opens the existing native pickers, model download and storage dialogs (including delete confirmation), and handles import, backup and restart actions. The demo uses in-memory responses and records external actions under `?calls`. It never contacts a service. The Shortcuts view takes the enabled groups from the host. The demo shows the current desktop list, including bindings to retire in S6.

### Taken over from today

These have the same meaning and arguments as today:

- `setMic`, `setInputGain`, `setGate`, `setMixGain`
- `testMics`, `stopTests`, `refreshDevices`
- `calibrate`, `stopCalibration`, `onMeters`
- `setLatency`, `startSyncTest`, `stopSyncTest`

### Changed

- **`chooseOutput(key)`** has no channel: there is only one output.
- **`setDefaultDifficulty(difficulty)`** applies until a singer chooses.
- **`setVolume(which, gain)`** covers all five volumes.

### New: nothing underneath yet

The app thread builds these, or the overseer decides against them.

| Command | View field | What for |
|---|---|---|
| `setMicName`, `setColor`, `setMark` | `micName`, `color`, `mark` | The fields are in `PlayerConfig`; no command sets them yet |
| `setMicDelay(id, ms)` | `micDelayMs` | Today the delay is only measured; the drawing has a slider for it |
| `calibrateAll()` | | One microphone after the other |
| `setOffTonight(id, off)` | `offTonight` | Takes the place of today's "players tonight" count (`PlayerConfig.active`) |
| `forget(id)` | | Frees the slot. It needs two presses. |
| `setHeard(id \| null)` | `heardId` | "Test in the speakers". While the page is open every microphone is tested so its meter moves, but only this one is heard. Today a tested microphone is heard through its MIX. |
| `copyLoudness(fromId)` | | GAIN and GATE of one microphone for all |
| `setVoicesVolume(gain)` | `voicesVolume`, `volumes.voices` | All microphones together, over each one's MIX |
| `setStartWhen`, `setAskNewMic` | `startWhen`, `askNewMic` | **New switches of the drawing** |
| `chooseChannels(key)` | `channels` | Today the channel pair is part of the output's key (`device\|offset`); the drawing shows it as its own list |
| `setHoldPicture(on)` | `holdPicture` | "Lyrics ahead of the music? Hold the picture back" |
| `setVolume('between' \| 'voices', …)` | `volumes` | Today music between songs is only on or off; voices is new |

The view also has these new fields:

- `connected`, `deviceLabel`
- `devices` (input devices with `stereo`)
- `outputName`
- `micDelays` (counts of calibrated and estimated)

## Every setting of today, and its page

There are four places today:

- the DJ panels in `packages/dj-panels` (**AI** Audio Input, **AO** Audio Output, **GP** Game Player card, **PP** Preview Player, **SB** Songbook)
- the app's panels in `apps/desktop/src` (**SP** `panels/settings.tsx`, plus `panels/layout.tsx`, `panels/sources.tsx`, `panels/usdb.tsx`, `panels/youtube.tsx`, `party/panel.tsx`)
- the Creator's settings and dialogs (`packages/creator-panels`, `apps/desktop/src/creator`)
- the editor (`packages/editor`)

"Built" means the control is in this package now. **Drop** means it only served the DJ.

### Microphones

| Setting | Where today | Stored in | Page | Note |
|---|---|---|---|---|
| Device and channel of each microphone | AI dropdown | `players` → `PlayerConfig.mic` | Microphones | Built (card: Device, Left/Right/Mono) |
| GAIN | AI fader | `PlayerConfig.input_gain` | Microphones | Built (table) |
| GATE | AI fader | `PlayerConfig.threshold` | Microphones | Built (table, with the gate as a tick on the meter) |
| MIX | AI; GP; phone DJ page | `PlayerConfig.mix_gain` + `mix_boost` | Microphones | Built (table) |
| Mute a microphone during a song | GP; phone DJ page | `PlayerConfig.mix_muted` | Microphones: no control | It is a live control, not a setting. It belongs on the pause screen and the phone (S5); here MIX at 0 % does the same |
| Difficulty | AI, per player; phone DJ page | `PlayerConfig.difficulty` | Microphones, All microphones | Default for singers who have not chosen |
| Delay calibration | AI Calibrate | `PlayerConfig.calibrations` (per output) | Microphones | Built (Calibrate, Calibrate all, the slider, the card's line) |
| Players tonight (1–4) | `party/panel.tsx` −/+ | `PlayerConfig.active` | Microphones | Becomes "Off for tonight" on each microphone |
| Name, colour, mark of a microphone | not in the interface | `PlayerConfig.mic_name`, `color`, `mark` | Microphones | Built (card). Needs commands. |
| Singer's name on a microphone | Sessions panel; phones | `PlayerConfig.singer_name` | Phones (the queue) | Who sings, not how the microphone is set up: S2/S3 already do it on the phone |
| DJ microphone: device, gain, gate, volume, on/off | AI DJ card; PP | `dj-mic` → `DjMicConfig` | **Drop** | Only for the DJ's announcements |
| New: start a song when everyone was heard | | | Microphones | **New**, control built |
| New: a microphone goes away (song goes on or pauses) | | | Microphones | Deferred, unmounted in `later.tsx` |
| New: ask on the TV to name a new microphone | | | Microphones | **New**, control built |
| New: voices in the speakers (all microphones) | | | Microphones and Sound | **New**, one value on both pages |
| New: copy GAIN and GATE to all | | | Microphones | **New**, button built |

### Sound and timing

| Setting | Where today | Stored in | Page | Note |
|---|---|---|---|---|
| Game output device | AO Game card | `outputs.game` | Sound and timing | Built (device list, channel list, Refresh) |
| Preview output (DJ headphones) | AO Preview card | `outputs.preview` | **Drop** | Only for the DJ |
| Game volume | GP; game bar; phone; volume key | `outputs.game.gain` | Sound and timing: "Everything" | Built |
| Preview volume | PP | `outputs.preview.gain` | **Drop** | Only for the DJ |
| LATENCY (per output) | AO; sync test bar | `outputs.latency_ms` | Sound and timing | Built with the bent scale, 0–800 ms |
| Vocals and instrumental gains | GP; phone | memory only, kept for the following songs | Sound and timing: "Original singer", "Music" | Saved starting volumes |
| Music between songs | `party/panel.tsx` toggle; phones | `app.disable_background_music` | Sound and timing: "Music between songs" | Volume, 0 % is off |
| New: songs without separate tracks | | | Sound and timing | Deferred, unmounted in `later.tsx` |
| New: if the output goes away / when it is back | | | Sound and timing | Deferred, unmounted in `later.tsx` |
| New: hold the picture back by LATENCY | | | Sound and timing | **New**, switch built |
| New: volumes from a phone, and how long they last | | | Sound and timing | Deferred, unmounted in `later.tsx` |

### Game

| Setting | Where today | Stored in | Page | Note |
|---|---|---|---|---|
| Lyrics hiding | GP Rules; phone | memory only | Game | Party rule; also on the pause screen |
| Speed round | GP; phone | memory only | Game | |
| Song speed | GP menu; phone | memory only, back to 1× with each song | Game: no control | It is for one song: on the pause screen and the phone, not in settings |
| Note bar style (white/black) | SP Game card | `app.note_bar_style` | **Retired** | Translucent pills ignore noteBarStyle. The message field stays until S6. |
| Grid lines | SP | `app.hide_grid_lines` | Game | |
| Hide notes, hide points (blind mode) | not in the interface | memory only (core) | Game | Built |
| New songs are for (which players) | `party/panel.tsx` | `party.json` | Game | |

### Video and effects

| Setting | Where today | Stored in | Page | Note |
|---|---|---|---|---|
| Reduce effects | SP | `app.reduce_effects` | Video and effects | |
| Light or dark theme | SP | `app.light_theme` | Video and effects | Workshop and Songs |

### Songs and folders

| Setting | Where today | Stored in | Page | Note |
|---|---|---|---|---|
| Song folders: add, remove, rescan, show | `panels/sources.tsx` | `sources` | Songs and folders | |
| A folder on or off | `panels/sources.tsx` | `SongSource.enabled` | Songs and folders | |
| Show broken songs | `panels/layout.tsx` | `app.show_broken_songs` | Songs and folders | |
| Show blacklisted songs | `panels/layout.tsx` | `app.hide_blacklisted_songs` | Songs and folders | |
| Library columns | `panels/layout.tsx` | `app.visible_columns` and the `show_*_column` fields | Songs and folders | All 15 optional columns |
| Marks of a song (favourite, broken, blacklisted, note) | song menu and details; GP | `marks` | none | Data of a song, not a setting: they stay on the song |

### YouTube and USDB

| Setting | Where today | Stored in | Page | Note |
|---|---|---|---|---|
| USDB login, logout | `panels/usdb.tsx` | `usdb` | YouTube and USDB | |
| USDB as a source on or off | `panels/usdb.tsx` | `sources.usdb_hidden` | YouTube and USDB | |
| USDB texts kept here (Loaded / Favourites / All) | `panels/usdb.tsx` | `usdb-texts.mode` | YouTube and USDB | |
| Folder of the USDB texts | `panels/usdb.tsx` | `usdb-texts.folder` | YouTube and USDB | |
| Pause the texts' download | `panels/usdb.tsx` | `usdb-texts.paused` | YouTube and USDB | |
| Download the whole catalogue again | `panels/usdb.tsx` | `usdb.full_sync_done` | YouTube and USDB | An action |
| yt-dlp version and update | `panels/youtube.tsx` | none | YouTube and USDB | An action |
| The engine's own USDB account | Creator settings (`creator-panels` `usdb-account.tsx`) | engine `usdb-account.json` | YouTube and USDB | Next to the app's login, with "use the app's login" |

### Phones

| Setting | Where today | Stored in | Page | Note |
|---|---|---|---|---|
| Start the songbook with the app | SB | `songbook.auto_start` | Phones | |
| Songbook running now | SB | none | Phones | An action |
| Allow requests | SB | `songbook.requests_closed` | Phones | |
| Party PIN on or off, new PIN | SB | `songbook.pin_enabled`, `pin` | Phones | |
| Port | SB | `songbook.port` | Phones | |
| The code full screen | SB | none | Phones | An action ("Show the code on the TV") |

### Making songs

| Setting | Where today | Stored in | Page | Note |
|---|---|---|---|---|
| Video height of made songs | Creator settings (`song-format.tsx`) | engine `song-output.json` | Making songs | |
| Audio format of made songs | Creator settings | engine `song-output.json` | Making songs | |
| Folder for new songs | Add dialog; Start song | engine `song-output.json.folder` | Making songs | Also stays in the dialog |
| Language of new songs | Add dialog; Start song | `creator.language` | Making songs | Also stays in the dialog |
| Processing of a song (separation, lyrics source, Whisper model, passage, pitch, alignment, notes, melisma, hold notes, trim consonants) | Add and Fix dialogs | per song | Making songs: no control yet | Per song today. A page of defaults could come later; until then they stay in the dialogs |
| Replace what is done | Add and Fix dialogs | not kept | none | Per run |
| Engine start, stop, pause the queue | Creator panel | engine | Making songs | Actions |
| Models: download, storage, delete | Creator setup and storage | engine cache | Making songs | Actions |
| Editor: hidden tools | editor toolbar | `editor.tools.hidden` | Making songs | |
| Editor: automatic backups, how often | editor | `editor.backups` | Making songs | |
| Editor: microphone, its gain, pitch tolerance, pitch line | editor Voices | `editor.voices` | Making songs | The editor's own microphone, apart from the game's |
| Editor: view of a song (zoom, waveform, follow, source, volume, speed, tones, metronome) | editor toolbar | `editor.song.<id>.view` | none | Kept per song, where it is used |

### Language

| Setting | Where today | Stored in | Page | Note |
|---|---|---|---|---|
| Interface language | SP; first-start dialog | `app.language` | Language | English and Polish |
| Show tooltips | SP | `app.hide_tooltips` | Language | Help on screen |

### Shortcuts

| Setting | Where today | Stored in | Page | Note |
|---|---|---|---|---|
| List of keys | `panels/shortcuts.tsx` | fixed in `shortcuts.ts` | Shortcuts | Read only; nothing is stored |

### Log and problems

| Setting | Where today | Stored in | Page | Note |
|---|---|---|---|---|
| Today's log, log folder, data folder, crash reports, engine log | SP; Creator panel | none | Log and problems | Actions |
| Back up, restore | SP | all documents but `usdb` and `party` | Log and problems | Actions |
| Take over Ultrastar DJ, import Creator Tool projects | SP | none | Log and problems | Actions |

### Kept without a control

| Setting | Stored in | Note |
|---|---|---|
| Place and size of the main window | `app.dj_window` | Kept by itself on close; no control, as today |
| Place of the Game Player card, shown or hidden | `app.now_playing_*` | **Drop** with the card (S6): only for the DJ |
| Engine choices by environment variable (`ULTRASTAR_*`, model caches) | environment | For developers, not the room |
| Old fields moved on start (`lyrics_offset_ms`, `app.difficulty`, `calibrated_total_ms`, `calibration_output_key`), `creator.unfinished` | documents | Internal |

## Decided by the overseer (2026-12-19)

1. Difficulty stays each singer's own (D13), chosen on the phone. The row under "All microphones" is the default for a singer who has not chosen: `defaultDifficulty`, `setDefaultDifficulty`.
2. LATENCY keeps 0–800 ms. The track bends (`bent` in `src/slider.ts`) so the drawing's marks sit at their values: 15 ms a quarter in, 100 ms in the middle, 225 ms three quarters in.
3. Music and Original singer are saved: the values a song starts with.
4. Music between songs is a volume; 0 % is off.
5. `setHeard` stays; the app and audio threads build it.
6. Of the new switches only "Start a song when" is built underneath. Off the pages, code kept in `src/ui/later.tsx` (mounted nowhere): "A microphone goes away", "If it goes away", "When it is back", "Volumes from a phone", "Songs without separate tracks".
7. Dropped as DJ-only: the preview output and its volume, the DJ microphone, the Game Player card's place. The library columns stay (Songs and folders). The light theme stays for Workshop and Songs.
8. `npm test` starts no browser; browser tests are `npm run test:browser` (`test/browser/*.test.ts`), run through `tools/heavy.sh`.



## What is not checked

- No one has used the window with a remote control or a TV across a room. All of it works with the keyboard and the mouse.
- The window is not wired into the app; the app thread does that.

## Songs behind the row

Mount `<Songs page={page} host={host} />` from `@uk/sofa` with the package stylesheet, in a container with a height. The root document's `data-theme="light"` selects the light palette. Use the same translated Page as Settings. Merge the package language keys into the app's two dictionaries.

[The SongsHost contract](src/library/host.ts) uses the desktop library's live accessors. Pass `columns: () => settings().columns`, query, changeQuery, result, scanning, sources, songAt, rowCount, selectedRow, select, markOf, changeMark and numbers from library state. The host owns filtering, visible broken/blacklisted songs, sorting and revision handling. The page draws a window into that order. Supply failures, party, activePlayers, playerName and enqueue from party state. Use the existing commands for requests (string ids), queue entries (numeric ids and zero-based destinations), singer assignments, details and file links. Adapt edit by resolving the id to the app's full SongRow if needed. Session and shortcut buttons are optional host actions. Leave Creator-only jobs and pending rows in Workshop.

Use / or Ctrl/Cmd+F for search. Enter from search selects the first result. Up, Down, Page Up, Page Down, Home and End move the selection. Enter or Q picks singers before adding. I, double-click and right-click show details, H toggles favourite. Left and Right move between controls, including filter lists whose values change with Up and Down. Change duet voices by opening the singers on an entry. Reorder with the arrows or drag a row.

Build the demo and use `?library&lang=pl&theme=light` or `?library` for English dark. The [fake host](demo/songs.ts) uses 420 songs and records external actions without opening files or services.
