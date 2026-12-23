# Contributing

Bug reports, ideas and changes are welcome. The most useful thing at the moment: **try it on a system that is not Bazzite with
KDE**, and say what happened. The [README](README.md) says how to build it.

## Report a problem

Say what you did, what happened, what you expected, and your Linux distribution, desktop and microphones. Settings → **Log and
problems** has the logs. Read them before you attach them: they can name your songs and folders. **Never attach songs,
recordings or lyrics** that are not yours to share.

A problem in the original [Ultrastar DJ](https://github.com/retotito/Ultrastar-DJ) or
[Ultrastar Creator Tool](https://github.com/retotito/UltrastarCreatorTool) belongs there.

## Where things are

| Folder | Contents | Read |
|---|---|---|
| `apps/desktop/` | The app: windows, commands, the page | [README](apps/desktop/README.md) |
| `crates/` | The Rust core | [README](crates/README.md) |
| `packages/` | The TypeScript packages of the page | [README](packages/README.md) |
| `creator/` | The Ultrastar Creator Tool; `creator/backend/` is the song engine | [CONTRIBUTING](creator/CONTRIBUTING.md) |
| `docs/ui/` | The drawings and rules of the interface | [README](docs/ui/README.md) |

## Rules for the code

- **No media in the web view**: no `<audio>`, `<video>`, WebAudio, `getUserMedia`, `MediaRecorder` or iframe for anything the
  user hears, sings into or is scored on, and no `setTimeout` or animation frame as a time source. The Rust core plays,
  records and keeps time; the page draws.
- **The song engine (`creator/backend/`) is not rewritten.** Changes are additions: new functions in
  `creator/backend/services/` with unit tests, new endpoints next to the old ones, new parameters whose default behaves as
  before. No change of models, versions or defaults.
- **Behaviour from Ultrastar DJ comes with its tests**: port the tests first, then the code that makes them pass. Where its
  documents and its code disagree, the code and its tests win.
- Units in names (`gap_ms`, `video_gap_sec`). Nothing in an audio callback allocates, locks or logs.
- **Which crate may use which**: `uk-core` uses no other crate of ours and does no I/O. The others use `uk-core` only;
  `uk-usdb` and `uk-songbook` also `uk-store`. `uk-http` uses none of ours, and every crate that speaks to a server uses it.
  Only `uk-app` wires them together, without Tauri, so it can be tested without a window; `apps/desktop/src-tauri` is the
  windows, commands and events around it.
- libmpv and PortAudio are loaded when the app runs, with declarations written by hand: the build needs no headers of them.
- **Two languages, English and Polish.** Every text the user sees has a key and is in both files. If you do not speak Polish, say
  so; somebody will help.
- Few dependencies in the page, with exact versions. Solid 2 is new: check that a library supports it, and read
  [these notes](spikes/s5-webview/SOLID2-NOTES.md) first.

## Tests

New behaviour has a test, and all tests pass before you send a change. Say plainly what you could not test.

```sh
(cd crates && cargo test --workspace --locked)
(cd packages && npm run build && npm test)
(cd apps/desktop && npm run build && npm test)
(cd apps/desktop/src-tauri && cargo test --locked)
(cd creator/backend && ../../.venv/bin/python -m pytest)
```

The tests of the pages in a browser (`npm run test:browser`) need a Chromium: one that Playwright has left, or its path in
`CHROMIUM`. Without one they are skipped.

- **Tests must not touch the user's sound.** What plays or records runs in `tools/own-sound.sh <command>`, a sound server of
  its own. A test that needs a real speaker or microphone says so in its name and is started by hand.
- With less than 32 GB of memory, limit the builds: `CARGO_BUILD_JOBS=4`. `tools/heavy.sh <command>` runs a job inside a memory
  limit.
- Start the app with `--data-dir <folder>` when you try things out: your own settings and scores stay untouched.

## Commits

- Small ones, with a message like `feat(core): …`, `fix(editor): …`, `docs: …`.
- **Never commit** audio, video, models, song texts, covers or data of the app, also not in a test: invent them, as the files in
  `fixtures/` do. `local/` is ignored by git and is the place for such things.
- What you send is under the project's licence, [GPL-3.0](LICENSE).
