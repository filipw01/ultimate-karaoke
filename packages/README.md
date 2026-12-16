# Packages

TypeScript without a framework, for the app's interface. One npm workspace:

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
