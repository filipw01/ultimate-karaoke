# @uk/dj-panels

> **Status:** Current · **Last updated:** 2026-12-17

The DJ's panels and players as Solid 2 components, after Ultrastar DJ. They keep nothing: they show the core's view and call it.
Sound, microphones and time are the core's.

| Component | Shows | Calls |
|---|---|---|
| `AudioOutput` | `AudioView.output` | `AudioOutputHost` |
| `AudioInput` | `AudioView` | `AudioInputHost` |
| `GameDisplays` | `DisplaysView` and the players of the `AudioView` | `DisplaysHost` |
| `GamePlayer` | `GamePlayerView`, and the players and the game's volume of the `AudioView` | `GamePlayerHost`, `GamePlayerWindow` |
| `GameBar` | `GamePlayerView`, and the game's volume of the `AudioView` | `GamePlayerHost` |
| `SyncTestBar` | `AudioView.output` | `setLatency` and `stopSyncTest` of the `AudioOutputHost` |
| `PreviewPlayer` | `PreviewView`, and the preview's volume and the DJ's microphone of the `AudioView` | `PreviewHost`, `PreviewWindow` |
| `Songbook` | `SongbookView` | `SongbookHost` |
| `Sessions`, `SessionSummary`, `ScoreCharts`, `SessionPill` | `SessionsView` | `SessionsHost` |

`npm run demo -w @uk/dj-panels` writes `local/demo.html`: all of them with a core that only pretends, and buttons for what goes
wrong.

## Mounting

```tsx
import '@uk/dj-panels/style.css';
import { AudioOutput, TITLES } from '@uk/dj-panels';

<Panel title={t(TITLES.audioOutput)}>
  <AudioOutput page={{ t, tip, failed }} view={audio().output} host={host} />
</Panel>
```

- A component is what is inside the panel; title, ✕ and scrolling are the app's. Mount it when the panel opens and take it away
  when it closes: then it ends the mic tests, the calibration and the sync test.
- **`page`**: the app's `t`, its `tip` (undefined when tooltips are off) and what it does with a failed command.
- **`view`**: the last `AudioView` of `audio_view()` and `AudioChanged`; the app throws away one with an older `revision`. The
  types are those of `crates/uk-app/src/desk/view.rs` (a test compares them).
- **`host`**: one function per command of [uk-app's README](../../crates/uk-app/README.md). Each rejects with a text for the DJ.
- **`onMeters`**: the core's `Meters` from a Tauri channel, 20 a second, only while the panel is open. They are drawn at
  once, past the reactive state.
- **`playing`** of `AudioOutput` (what plays there now, at the top right of a card) can be left out.
- **`DisplaysView`, `DisplaysHost`** ([displays-host.ts](src/displays-host.ts)) are for the app to fill: it has the windows.
  The rules are in `uk_core::displays`. Which screen a window goes to and whether it was fullscreen is remembered without the
  panel. The picture of the sync test is drawn by `@uk/game-view` on the displays.
- **`effects`** of `GameDisplays`: after a song with stutters it offers "Reduce effects", the switch of Settings. A display's page gives
  `FrameMonitor` of `@uk/game-view` every message and every frame and sends its counts to the DJ's window after the song; there
  `struggled(counts)` of any display is `stuttered`, until the next song's counts. DJ adds up both displays; here each one counts for itself, so
  that a smooth one does not hide the other. DJ's own hint is the app's: once per run, not while the effects are reduced, 10 seconds,
  `effects_hint.title` and `.detail` with "Open Settings" and "Ignore".

## The Game Player card

It is no panel: the app puts `GamePlayer` once over its whole window, while the card is not put away. It brings its frame, its
title and its ✕, is moved by its header and stays inside the window.

The app puts the [`GamePlayerView`](src/player-host.ts) together, with a new `revision` for every change:

| Part | From |
|---|---|
| `state`, `speed`, `speedRound`, `lyricsHiding`, `speedDrop`, `position`, `countdown`, `busy`, `canSkipToLyrics`, `anyDisplayOpen` | `stage.view()` |
| `playButton`, `canPlay`, `canGetReady`, `canHome`, `canStop` | `uk_core::playback`. `canSkip`: while it plays or is paused |
| `tracks`, `picture` | `playback.view()` (`has_separate_tracks`, the gains, `backdrop`) |
| `song`, `loading`, `singers`, `duet`, `isSingleScreen` | The app's party and displays |

- **`onLevels`**: `playback.level_rms()` and the desk's meters in one message, 20 a second, only while the card is there.
- **`nowSec`**: the core's clock. The card draws elapsed and remaining from `position` and asks for nothing in between.
- **`assignVoices(true)`**: the singers changed since the voices were assigned; the app asks first and then plays.
- **`videoBox`**: the element the core's picture belongs in, null when it is gone. The card lies over other things, so the
  picture has to lie over the page there, or everything behind the box has to be open.
- **`place`** is where it was put; `moved` comes once, when it is let go.

## The bar over the game

`GameBar` is for single-screen mode, where the game fills the DJ's window: pause, stop, the two skips, the song's volume and the
speed while a song runs or is paused, "Back to DJ window" on the score screen, nothing otherwise. It draws only itself. Where it is,
when it is there and the keys are the layer's under it.

- Nothing in it keeps the focus, so that no button answers the release of the Space that paused, nor Escape.

`SyncTestBar` takes its place while the sync test runs: the flashes cover the Audio Output panel, so LATENCY is here too, beside "Stop
test". Mount it while `syncTestRuns`, and keep the panel below it mounted: the test ends when the panel goes. The fader has the focus,
so the layer lets the arrow keys through; Escape (`stopSyncTest`) is the layer's.

## MIX

Above 100 % it makes a voice louder, up to +30 dB. `mixGain` of a player and `volume` of the DJ's microphone are one factor, 0 to
31.6; where the knob is for it is `src/mix.ts`, as `uk_core::players::mix_scale`. `Meter.quiet` is the answer of the core's
`QuietMicWatch`: the player's card and the Game Player then say which knob to raise.

## The Songbook panel

A panel like the first three, titled `TITLES.songbook`. After every `SongbookNews::Changed` the app puts the
[`SongbookView`](src/songbook-host.ts) together from `SongbookService`:

| Part | From |
|---|---|
| `status` | `songbook().status()` as it is |
| `urls` | `songbook().urls()` |
| `qr` | `code()`: its `qr`. The page only draws the squares |
| `isCodeFullScreen` | The one switch for all displays, `DisplayMessage.code_full_screen` for `@uk/game-view` |

- `SongbookHost` has the functions of `uk_songbook::Songbook`, one to one. `start` need not reject when the server does not start:
  the panel shows `status.error`.
- **The code full screen**: a click on it (`setCodeFullScreen`) shows it on every open display. Without one, and in single-screen mode,
  the app puts `<FullScreenCode page qr url pin close />` over its whole window, the game included, while the switch is on; any key
  or click closes it. The switch goes off before a song's countdown, with the songbook and when the last display closes.
- Guests can open it when `qr` is there: then DJ's button in the sidebar is green (`window.songbook_active`).

## Singing sessions

`Sessions` is a panel, titled `TITLES.sessions`. `SessionSummary` and `ScoreCharts` go over the app's whole window, with the panel still
open behind them; they bring their frame and close with Escape, ✕ or a press beside them. `SessionPill` is for the line under the
library while a session is open. The app makes the [types](src/sessions-host.ts) from `uk_core::history` with the interface's "Player 1"
for who has no name:

| Part | From |
|---|---|
| `SessionsView.open`, `past` | The `SingingSession`s with the number of their `Performance`s, a new view after every change |
| `SessionsView.singers` | The players with a microphone, `singer_name` |
| `summaryOf` | `SessionSummary::of` the session's songs, with `counts_as_play()` and `heard()` of each, and `ScoreLines::of` the same songs |
| `scoreLines` | `ScoreLines::of` all songs or one session's, with `evenings()`, `average()`, `best()`, `latest()` |

- A summary and a chart are what was asked when they opened; a song that ends meanwhile is not in them. As in DJ.
- `window.openSummary` is also called after the session ended, `endSession` says which one that was.
- **Dates**: the texts hold .NET formats (`{0:d MMM yyyy, HH:mm}`, `{0:m\:ss}`) and get ms since 1970, or seconds. The app's `t` gives
  them to `formatTime` of this package.
- The lines are drawn by [score-chart.ts](src/score-chart.ts), with DJ's eight colours. Who is drawn keeps their colour.

## The Preview player

It belongs at the top of the column beside the library, above the queue, and is always there. It brings its title, as high as
the search row beside it (`--top-bar-height`).

| Part of [`PreviewView`](src/preview-host.ts) | From |
|---|---|
| `isLoading`, `isPlaying`, `atCoreSec`, `positionSec`, `lengthSec` | `playback.preview().view()` as it is |
| `song`, `picture` | The library, by the view's `song_id` |
| `showsVideo` | The app's pass of `preview().show_on(…)` has a first picture |
| `canLoad` | No song is being sung |

- **`onLevels`**: `preview().level_rms()` and the DJ's microphone of the desk's meters (`playerId` 0, null when it is off) in one
  message, 20 a second.
- **`videoBox`**: the element the core's picture belongs in, null when it is gone. The player is see-through there; what the app
  puts behind it (the column, the window) has to be as well.
- **`setVolume`** is the desk's `set_volume(Preview, …)`, `toggleDjMic` its `toggle_dj_mic(false)`.
- The app pauses it when the game fills the DJ's window, and tells why a song could not be loaded.

## Looks

The classes are the app's (`controls.css`), the own ones begin with `ukd-`. Colours of Ultrastar DJ that `tokens.css` does not
have yet are at the top of `style.css`, each with the name under which the app can give it: `--meter-low`, `--meter-warn`,
`--meter-clip`, `--single-screen`, `--stage-progress`, `--stage-text`, `--stage-pill`, `--stage-track`.

Texts: English and Polish. `languages/*.json` has only DJ's keys and, but for "this computer" below, DJ's translations. Where the app has a key, the text is the same (a test
compares them).

## Different from Ultrastar DJ

- The Songbook panel says "this computer", not "this Mac".
- The songbook has no public link: guests' phones are in the same Wi-Fi.
- A calibration says how it goes in its player's card, not at the end of the panel, and can be stopped.
- Nothing can be tested or calibrated while a song runs; DJ refused it only after the press.
- Why the songbook did not start is in its panel, not in a window over everything; a port is taken when it is finished, not with
  every digit.
- The gold of a session's best score is darker in the light look: DJ's is hard to read there.
- A fader sends only its newest value and waits for the answer before the next one.

Measured in WebKitGTK, 1920 × 1080: five microphones with ten meters, 60 messages a second: 61 frames a second, 95 % within
18 ms, the longest 19 ms. At rest nothing is drawn. The Game Player card with a song and four singers: 61 frames a second, the
longest 18 ms. The Preview player with a song and the DJ's microphone: 62, the longest 17 ms.
The score charts with 64 songs, the pointer moving over them: 62.
The bar over the running game of `@uk/game-view` with two singers (`?panel=game` of the demo): 60 with it and without it, also
while it comes and goes; the longest 18 ms.

## Tests in a browser

`test/*.browser.test.ts` press the real components with a real mouse and keyboard, in a Chromium without a window: what has the
focus shows only there. The page is built without a bundler (`test/browser/build.ts`). The Chromium is the one in `CHROMIUM` or one
that Playwright has left in `~/.cache`; without any these tests are skipped and say so.
