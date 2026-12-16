# The desktop app

One window for the DJ and the Creator: Tauri 2, SolidJS 2 and Rust. Rust keeps the library, the settings and the engine;
the page draws. What is built so far: the main window, the library, the Layout, Sources and Settings panels, 13
languages, two themes, and starting and stopping the song engine. Media, USDB, the queue and the Creator's screens come
later and say so.

## Run

```sh
npm install
npm run build                                   # type check, then the page into dist/
cargo run --release --manifest-path src-tauri/Cargo.toml
```

Options of the program:

| Option | Meaning |
|---|---|
| `--data-dir <folder>` | Keep library, settings and engine data there, not in `~/.config/UltimateKaraoke`. For tests |
| `--songs <folder>` | Add this song folder at the start (it is only read) |
| `--engine-python <file>`, `--engine-folder <folder>` | Another Python or engine than `.venv` and `creator/backend` of this repository |
| `--check <folder>` | The app drives itself, writes `check.json` and pictures to the folder and closes. Exit code 1: something was not as expected |
| `--export-bindings` | Write `src/bindings.ts` from the Rust commands (`npm run bindings`) |

On a first start without `--data-dir`, the settings of Ultrastar DJ are taken over (they are only read).

## Test

```sh
npm test                                        # the page's logic
npm run check                                   # types
cargo test --manifest-path src-tauri/Cargo.toml
tools/nested.sh src-tauri/target/release/ultimate-karaoke --data-dir local/data --songs <folder> --check local/check
```

`tools/nested.sh` runs a program in a screen of its own that nobody sees (KWin, Linux only). `tools/make-songs.mjs`
writes a folder of invented songs to try a large library.

A check on the real desktop needs the screen switched on: a screen that is off draws no frames, and the check gives up
after two minutes (exit code 3).

## Where things are

| | |
|---|---|
| `src-tauri/src/library_view.rs` | Rows, search, filter numbers: pure, over `uk-core` |
| `src-tauri/src/desktop.rs` | The state of the app: library (`uk-store`), marks, settings |
| `src-tauri/src/engine.rs` | The engine as the app uses it (`uk-engine`) |
| `src-tauri/src/commands.rs` | What the page can ask for |
| `src/bindings.ts` | Generated; a test fails when it is out of date |
| `src/library/`, `src/panels/`, `src/creator/` | The screens |
| `src/shortcuts.ts` | All keys. The web view's window handles them, never GTK |
| `src/styles/tokens.css` | All colours and sizes |
| `../../languages/` | All texts. A new one goes into all 13 files, sorted; its key is checked by the compiler |

Read [`SOLID2-NOTES.md`](../../spikes/s5-webview/SOLID2-NOTES.md) before writing interface code: Solid 2 is not Solid 1.

## How a search goes

The page has all songs as a plain array (`songs`). For every change of the search, the filters or the order it asks
`query_songs` once; Rust answers with the order as indexes into that array and the numbers for the filters. One question
at a time, and the newest wins (`src/latest.ts`). A `revision` ties an order to its rows: when the library changes, the
page fetches the rows again before it shows the new order.
