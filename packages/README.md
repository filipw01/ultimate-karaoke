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

## `@uk/engine-client`

```ts
const engine = createEngineClient({ baseUrl: 'http://127.0.0.1:8001/api' });
const { items } = await engine.getProcessingQueue();
```

- The methods have the names and arguments of the Creator Tool's `services/api.js`, with three differences:
  `saveAssetsMeta` takes an object instead of nine values, `saveMicTrail` sends the form the endpoint needs (the original
  sent JSON, which it refuses), and `streamGenerate` returns a function that stops it, as the other streams do.
- A failed request throws an `EngineError` with `status` and `detail` (the engine's explanation, fit to show).
- An aborted call rejects with an `AbortError`. To stop the engine's work as well, call the `cancel…` method. Only for the
  YouTube downloads closing the stream is enough.
- `types.ts` is written by hand from `creator/backend/main.py`. Change both together.
- Not in the client, because no interface uses them: `/transcribe`, `/splice-recording`, `/reference/*`, `/test-vocal`.

### Open

The endpoints of [docs/plan.md §6.4](../docs/plan.md). Their place is "Processing queue" in `client.ts`:

- [ ] `POST /processing-queue/{id}/retry`: one song again from a step, with settings
- [ ] `POST /processing-queue/retry`: several songs with the same settings
- [ ] `POST /processing-queue/pause` and `/resume`
- [ ] `DELETE /processing-queue/{id}`
- [ ] `POST /processing-queue/library`: generate a library chart again
- [ ] `GET /processing-queue`: the step list per song (`QueueItem` in `types.ts`)
