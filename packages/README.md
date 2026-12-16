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
