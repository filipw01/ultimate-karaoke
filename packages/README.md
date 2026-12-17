# Packages

TypeScript for the app's interface, without a framework except `@uk/editor`, `@uk/dj-panels` and `@uk/creator-panels` (Solid 2). One npm workspace:

```sh
npm install
npm run build   # strict type check; nothing is written
npm test        # Node's test runner
```

| Package | What |
|---|---|
| `@uk/chart` | Everything about a chart's text: reading and writing UltraStar files, duets, the beat grid, checks, tags, the editor's tools, pitch. No DOM, no dependencies. Its charts for tests are in [fixtures/charts](../fixtures/charts/README.md) |
| `@uk/engine-client` | The engine's HTTP API: typed requests and answers, event streams, polling |
| `@uk/editor-model` | The chart editor without its view: the state, every command as a pure function, undo, the key map, opening, saving and the text view. No DOM, no audio, no network |
| `@uk/editor-view` | The editor's canvas (piano roll) without a framework: where things are, what is under the pointer, what a drag does, drawing a frame. No clock, no audio |
| `@uk/editor` | The whole editor as one Solid component: toolbar, piano roll, menus, windows, saving. The app gives it the engine, the sound and a few answers |
| `@uk/game-view` | The singers' screen: start view, "get ready", countdown, lanes and lyrics, scores. The Rust core computes, this draws. No clock, no audio |
| [`@uk/dj-panels`](dj-panels/README.md) | The DJ's panels for outputs, microphones and the game player (Solid 2). They show the Rust core's view and call it. No audio |
| [`@uk/creator-panels`](creator-panels/README.md) | The Creator's windows outside the editor (Solid 2): a song from own files, YouTube results with a preview, LRCLIB's versions, storage, the engine's settings. No audio |

The packages export their TypeScript source, so there is no build output to keep up to date. Vite reads it directly; the
app's `tsconfig.json` needs `allowImportingTsExtensions` and `noEmit`, as in Vite's template. Node needs version 26.

## `@uk/chart`

### Different from the Creator Tool's JavaScript

`test/original.test.ts` compares both on random charts; all else is the same.

- **Reading** (`parseUltrastar`), as Ultrastar DJ reads: `F:` is freestyle (was rap). `G:`, no space after the type, a tab
  before the text and a note without text are read (were lost). Reading stops at `E`. A `-` without a beat (`---`)
  is ignored (was a line break at beat 0).
- **Singer names** in USDB's `#VIDEO` form: `%2C` is a comma.
- **`mergePlaceholderNotes`** leaves the notes it is given as they were.
- **`trimPlaceholdersAgainstNotes`, `splitPlaceholderNotesByPitchRuns`** take and return the next free id: the parts after the
  first get their own (all had the same). No part ends after its placeholder.
- **`requantize`** does the same, but adds no empty `endBeat` to notes or `duration` to breaks.

## `@uk/engine-client`

```ts
const engine = createEngineClient({ baseUrl: 'http://127.0.0.1:8001/api' });
const { items } = await engine.getProcessingQueue();
```

- The methods have the names and arguments of the Creator Tool's `services/api.js`.
- A failed request throws an `EngineError` with `status` and `detail` (the engine's explanation, fit to show).
- An engine started with `--ask-before-downloads` refuses what needs something it doesn't have (409): the error's `downloads`
  names it, with size and licence, and `streamDownload` fetches it. `@uk/editor` has the question for the user.
- `doubtsOf(quality, match)` and `doubtsOfSong(item)` say what in a new draft is worth a look: one rule for the editor and the library.
- An aborted call rejects with an `AbortError`. To stop the engine's work as well, call the `cancel…` method. Only for the
  YouTube downloads closing the stream is enough.
- `types.ts` is written by hand from `creator/backend/main.py` and the services it calls. Change both together.
- Not in the client, because no interface uses them: `/transcribe`, `/splice-recording`, `/reference/*`, `/test-vocal`.

### Different from `api.js`

- `saveAssetsMeta` takes an object instead of nine values; `streamGenerate` returns a function that stops it.
- `saveMicTrail` sends the form the endpoint needs (JSON is refused).
- `pollGenerate` gives up when the session is gone or the engine doesn't answer five times in a row, and asks one question
  at a time.
- Every stream ends itself with its last event, so the server closing it isn't reported as a lost connection. An error in
  your event handler is no longer swallowed.
- `transcribeAudio` and `pollGenerate` start nothing when their signal is already aborted.
- A request that doesn't fit an endpoint (status 422) says which field: "artist: Field required".
- The log has addresses and errors, never answers; silent requests aren't logged.
- New: `retryQueuedSongs` and `queueLibraryChart`.

## `@uk/editor-model`

```ts
let state = openChart(await engine.getEditorData(id), { flags, sessionNotes });
state = moveNotes(selectNote(state, noteId), { beats: 4 });
const { notes, bpm, gapMs, extraHeaders, cleanupSegments } = saveRequest(state);
```

- **A command** takes the state and returns a new one. If it has nothing to do, it returns the state it was given. What the
  user should be told is in `state.notice`, as a code: the interface has the words.
- **A drag**: keep the state from before it, and call the command on that one with the whole distance for each mouse movement.
- **A key**: `keyName(event)`, `lookUpKey`, `runKey`. `runKey` returns null for what the view or the audio has to do.
- **Cleanup ranges**: after each change, undo too, send the engine `audioEdits(before, after)`.
- **Saving**: `unsaved(state)` says what to save. Call `markSaved` with the state that was sent: what changed meanwhile stays unsaved.
- [PARITY.md](editor-model/PARITY.md) lists everything the old editor does, who does it in the new one, and where the
  model differs.
- `UK_SONGS=<folder> npm test -w editor-model` opens and saves every chart in a folder of songs as well. It only reads.

## `@uk/editor-view`

```ts
let stage = createStage(editor, createViewport(editor, width, height)); // the app keeps it, and replaces it
canvas.onpointerdown = event => {
  canvas.setPointerCapture(event.pointerId);
  const { stage: next, effects } = pointerDown(stage, playback, pressOf(event, canvas.getBoundingClientRect()));
  …
};
drawFrame(ctx, { ...stage, ...playback, theme, arranged, peaks, pitchLine, voice, mic });
```

Look at it: `npm run demo -w editor-view`, then open `packages/editor-view/local/demo.html` in a browser as a file. It shows
two charts of the fixtures with a made-up voice and a playhead that only pretends to play. `demo/demo.ts` is also the
example for everything below.

What the app gives:

- **The canvas**: its size in CSS pixels in `stage.view` (`width`, `height`), its own size times `devicePixelRatio`, and the
  context scaled by that (`setTransform`).
- **Its events**: `pointerdown` (with pointer capture, so a drag goes on outside), `pointermove`, `pointerup`, `pointercancel`
  and Escape (`cancelGesture`), `pointerleave`, `dblclick`, `contextmenu`, `wheel` (the last two with `preventDefault`).
  While something is dragged beyond the canvas, call `pointerMove` with the same press for every frame: it scrolls a step each time.
- **What the gestures ask for** (`effects`): `seek`, `scrub` and `scrubEnd`, `tone` and `toneEnd`, `openMenu` with its target.
- **The playhead** (`playback`): `playheadMs`, `playing`, `metronome`, from the core's clock. While playing, for every frame:
  `follow`, then `drawFrame`. Otherwise draw when something changed.
- **`arranged`**: `arrange(editor)`, anew when `arrangedFor` says no. It holds what would be slow to work out for every frame.
- **Sound as numbers**, all optional: the `peaks` (0 to 1, with how many a second), and the pitch line, the vocal trace and the
  microphone as `PitchTrack`s: times in ms in song order, and MIDI pitches as they were sung. The view compares them with
  the notes. A track can grow in place; after a jump back take out what comes later.
- **The theme**: `DEFAULT_THEME` has the old editor's colours and fonts. Any CSS colour works. Heights are in `view.sizes`.

And after a command that isn't the pointer's (a key, a button, undo): `settle`, for arrow keys then `showSelection`, after a
jump `showPlayhead`. No keys but Escape while `stage.gesture` is there. What answers later (`markSaved`) goes through
`changeEditor`. Save when no gesture is going on.

The bar below the canvas is HTML: `barHandle`, `scrollToBar`, `barMarks` and `barPlace` give the places on it.

## `@uk/editor`

```tsx
import { Editor } from '@uk/editor';
import '@uk/editor/style.css';

<Editor session={id()} engine={engine} audio={audio} host={host} t={t} handle={open => (editor = open)} />
```

Look at it: `npm run demo -w editor` (a bundler build: through the heavy-job lock), then open `packages/editor/local/demo.html` in
a browser as a file. It has the charts of the fixtures, both languages and the light and dark look. The engine and the sound only
pretend (`demo/fakes.ts`): nothing is heard, the page says what it would have asked of the sound, and what is saved is gone with
the page. `?song=duet-p1-p2&language=de` opens another one.

What the app gives:

- **`session`**: the engine's id of the song. Another id opens the other song.
- **`engine`** (`EditorEngine`, [src/engine.ts](editor/src/engine.ts)): the client of `packages/engine-client`, or an object with the calls
  named in `EDITOR_CALLS`. Who wraps them (to log, to wait for the engine) goes through that list. `getAudioUrl`, `getCoverUrl`,
  `getBgImageUrl` and `streamDownload` answer at once, the others with a promise.
- **`audio`** (`EditorSound`, explained in [src/audio.ts](editor/src/audio.ts)): loads the song's sources, plays, pauses, seeks, loops,
  changes the speed, mixes, scrubs, plays one pitch, gives the waveforms. Notes as tones and the metronome's clicks come as a
  plan, all at once, so the core plays them to the sample. Its messages say where the song is, with two times; the page
  has no clock of its own. For the voices (`EditorVoices` in the same file) it gives the pitch of the song's vocals, opens a
  microphone and says what is sung into it, and records a passage. The pitch that comes is the one the game would score; the page
  draws it on the notes and counts no points.
  With the Rust core it is ready-made, in [src/core-audio.ts](editor/src/core-audio.ts):
  `coreAudio({ invoke, channel: listener => Object.assign(new Channel(), { onmessage: listener }) })`, one for the whole app.
- **`host`** (`EditorHost`, [src/host.ts](editor/src/host.ts)): `close` when the user leaves, and `settings`: small texts kept
  by key (the tools' layout, how often backups are made, the microphone; for each song its flags, notes, view and what needs no second look). If it has them also `openSong` with `neighbours` (the song before and
  after in the library's filter, "done, next song") and `processAgain`; with
  `knownTags` the library's tags are suggested.
- **`t`**: the app's, after it has merged `editor/languages/<code>.json` into its own files. Placeholders are `{0}`, `{1}`.
- **`language`** (optional): the app's language, for the names of languages and for dates.
- **`handle`**: gets `{ save, reload }` while a song is open. Before the app quits: `await editor?.save()`; when the engine has changed the
  song, `reload()`.
- **What it doesn't do**: a song that is opened, looked at and closed isn't written by the engine, not even for a library song.
  Only USDB is asked for a chart, once per song; the engine keeps the answer in the session.
- **What the engine wasn't sure about** comes from the song's row in `getProcessingQueue` (its quality notes and the lyrics' match). Those
  lines are marked in amber, ⚠ goes through them together with what is wrong in the chart, and ✓ beside it says one is fine. A song
  that is marked done, or that the engine knows nothing about, shows none.
- **Downloads**: a tool that needs one asks for it by itself. For the app's own calls the same question is there without the editor:
  ```tsx
  const downloads = new Downloads(engine); // one for the app
  <DownloadDialog downloads={downloads} t={t} language={language()} />
  const words = await downloads.withDownloads(() => engine.previewSegment(id, passage)); // asks, downloads, calls again
  ```
  After a no it throws `DownloadDeclined`: the user knows, so say nothing. `downloads.ask(list)` asks for a list one has already.
- **Styles**: `tokens.css` and `controls.css` of the app; the editor's own classes begin with `uke-`.
- **`theme`** (optional): the colours of the piano roll. Without it the roll is dark, as in the old editor, also when the app is light.
- **Vite**: `resolve: { dedupe: ['solid-js', '@solidjs/web'] }`, or there are two Solids.

While the editor is open it listens for keys on the window, except when the app has a `dialog` of its own open.

Inside: `session.ts` is the editor without a page (keys, playback, menus, saving), and has most tests. `ui/` draws it. `voices.ts`, `microphone.ts` and
`record.ts` are the tools that listen to somebody. The tests of singing along get the microphone's messages from `test/sung.json`, which `uk-audio`
made from a made-up voice (`test/voice/`, its first lines say how). The canvas reads
`session.stage` in an animation frame, only while something moves; everything else follows `session.state`.

Measured in WebKitGTK at 1920 × 1080 with 360 notes: 60 frames a second while playing, scrolling and dragging, at most 2 ms of
script for each; no frames while nothing moves.

## `@uk/game-view`

```ts
const painter = createPainter(canvas.getContext('2d'), theme);
const screen = createScreen();
channel.onmessage = message => { receive(screen, message); changed = true; };
const onFrame = () => {
  const now = coreClock();                       // performance.now(), moved to the core's clock
  if (changed || isMoving(screen, now)) drawScreen(painter, screen, around, now);
  changed = false;
  requestAnimationFrame(onFrame);
};
```

Look at it: `npm run demo -w game-view`, then open `packages/game-view/local/demo.html` in a browser as a file. Two fixtures
play through all screens with made-up singers. `demo/fake-core.ts` sends what the core has to send.

### What the core sends

JSON, one `type` each; the fields are explained in `src/messages.ts`. Songs, notes and states are the types of
`crates/uk-core` (`test/core.test.ts` compares them with the Rust source).

| Message | When | What |
|---|---|---|
| `settings` | at first, and when one changes | `noteBarStyle`, `hideGridLines`, `reduceEffects` |
| `display` | at first; players, microphones or songbook change | `players` with a microphone, `songbook` (`qr` as rows of booleans with the white edge, `pin`) or `null` |
| `song` | a song is loaded, and again before every round | `title`, `artist`, `bpm`, `gapMs`, `timeline`, `voices`, `lanes` (who sings here, which voice, `micDelayMs`) |
| `lyrics` | the DJ hides more or less of them | `hiding`: which words; the view does it as `lyrics_mask` |
| `stage` | state, a countdown or video changes | `state`, `countdown` (3, 2, 1), `speedDrop` (3, 2, 1 before the speed of a speed round falls back), `hasVideo` |
| **`tick`** | 20 to 60 times a second while playing; once on pause and continue | `atCoreSec`, `displaySec`, `clockSec`, `speed`, `running`, `scores`, `levels`, `beats` |
| `phrase` | a lane's phrase ended with a rating from 6 up, or full | `lane`, `atSec`, `rating`, `full` |
| `score` | before `stage` says `Score` | `atCoreSec`, `rows` (with `possibleScore`, `place` and `difficulty`), `stoppedAtSec`, `skippedNotes`, `speed` |
| `syncTest` | it starts, its latency changes, it ends | `running`, `firstClickCoreSec`, `latencyMs` |

A tick for two players has about 200 bytes:

```json
{"type":"tick","atCoreSec":812.402,"displaySec":63.118,"clockSec":63.198,"speed":1,"running":true,
 "scores":[4120,3890],"levels":[0.62,0.4],"beats":[0,395,1,7,1,394,0,4.2]}
```

- `beats` has four numbers per beat judged since the last tick: lane, beat, 1 or 0, row pitch. From `PitchTick`: leave out
  `beat` -1. Between two ticks of the view no beat may get lost, however often the core scores.
- **A view that comes late** gets everything once: `settings`, `display`, `song`, `lyrics`, `stage`, then a `tick` with all
  beats so far. The first tick after `song` is drawn settled, without flares.
- Between ticks the view goes on by itself from `atCoreSec`, for half a second at most. It also works out each singer's
  beat (`displaySec` minus `micDelayMs`, as `sung_beat_at`), so the fill glides.
- **Order for a round**: `song`, `stage` with `Playing`, `tick`. A jump inside a song: `song` again, then a `tick` with
  what still counts. It only goes forwards.
- The core counts the 3-2-1. In Ultrastar DJ the view did and told the core when it was over.
- A single singer of a duet sings the merged track. Send it as one more entry of `voices`.
- In the speed round the core changes `speed` in the ticks; the view has nothing to do for it.

### What the app gives (`Surroundings`)

- The canvas in CSS pixels, and `scale`, the device pixels for each. The canvas itself has `width × scale` pixels.
- `t(key)`: the raw text of a language file. Keys: `display.*`, `rating.*` and `difficulty.*` (the three names).
- The pictures, loaded: the app's logo, the song's cover, the cover from `blurPicture`, the song's background.
- **The fonts first**: wait for `document.fonts.load` of the theme's font in weights 600 and 700 before the first `song`.
  Then call `warmUp` on "get ready", after a change of size too, and draw again.
- What a click does: `isCodeAt` says whether it is on the songbook's code. The app then shows the code over the whole window.
- `showPlayhead`: a line at the song's beat. Off in Ultrastar DJ since its commit 43a96a2.

`FrameMonitor` gets every message and every frame, and tells after each song how evenly it was drawn. When `struggled(counts)`, the app
offers "Reduce effects".

While a video plays the canvas is transparent but for what is drawn. `hasVideo` turns true with the first frame of the
video, so the picture stays until then.

### Different from Ultrastar DJ

- A line of lyrics is drawn in one piece and swept by width, so Hindi, Arabic and others keep their joined letters. Scripts
  read from the right are swept from the right. A line too long for the screen gets smaller.
- The word for a phrase also shows in an empty lane: after the last phrase, and before a pause of more than three seconds.
  DJ's lane empties 0.1 seconds after the phrase, and the word with it.
- The stars of a full phrase fly from other places (C#'s random numbers are not repeated). The cup is drawn here, not taken
  from an icon font.
- Windows below 1200 × 720 get smaller start, "get ready" and score screens, where DJ cuts them off.
- The glows are pictures made once for each colour and size, in 15 steps for a flare.

### Speed

1920 × 1080 in WebKitGTK 2.54 (an invisible KWin session, as in spike S5), on a RX 9070 and on an integrated Radeon 610M, the
same on both: 60.0 frames a second with two and with four players and all effects, no frame over 25 ms in a minute. Our code
takes 0.5 ms a frame on average and 2 ms at most with four players. The frames were counted in the page, over a moving
background, not over a video.
