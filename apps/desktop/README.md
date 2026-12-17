# The desktop app

One window for the DJ and the Creator: Tauri 2, SolidJS 2 and Rust. Rust keeps the library, the settings and the engine;
the page draws. What is built so far: the main window, the library, the Layout, Sources and Settings panels, 13
languages, two themes, and the Creator up to the draft: adding songs, the processing queue, Fix and retry, and the
engine's first-use downloads. Media, USDB, the singers' queue and the editor come later and say so.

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
| `--check-part creator` or `real` | With `--check`: the Creator with invented work, or one song with the real engine (see Test) |
| `--check-seconds <n>` | With `--check`: when it gives up, instead of 170 |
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

The Creator's check drops twenty songs on the window, lets them fail at every step and retries them from the dialog.
`tools/fake-engine` is the real engine with invented work instead of models and network:

```sh
tools/creator-songs.py local/creator-songs
UK_FAKE_SETUP=1 tools/nested.sh src-tauri/target/release/ultimate-karaoke --data-dir local/data-creator \
  --songs local/creator-songs/library --engine-folder tools/fake-engine --check local/check-creator --check-part creator
```

`--check-part real` needs the models: it queues the one file in `new-songs/` beside the `--songs` folder with the real
engine and waits for its draft (several minutes and up to 8 GB of memory).

A check on the real desktop needs the screen switched on: a screen that is off draws no frames, and the check gives up
after three minutes (exit code 3).

## Where things are

| | |
|---|---|
| `src-tauri/src/library_view.rs` | Rows, search, filter numbers: pure, over `uk-core` |
| `src-tauri/src/desktop.rs` | The state of the app: library (`uk-store`), marks, settings |
| `src-tauri/src/engine.rs` | The engine as the app uses it (`uk-engine`) |
| `src-tauri/src/commands.rs` | What the page can ask for |
| `src/bindings.ts` | Generated; a test fails when it is out of date |
| `src-tauri/src/creator.rs` | Audio files from the disk to the engine, and what the Creator remembers |
| `src/library/`, `src/panels/`, `src/creator/` | The screens |
| `src/creator/jobs.ts` | The engine's queue as the table shows it: pure and tested |
| `src/creator/state.ts` | Asks the queue, merges it with the library, and everything that can be done with it |
| `src/check*.ts` | The self-checks |
| `src/shortcuts.ts` | All keys. The web view's window handles them, never GTK |
| `src/styles/tokens.css` | All colours and sizes |
| `../../languages/` | All texts. A new one goes into all 13 files, sorted; its key is checked by the compiler |

Read [`SOLID2-NOTES.md`](../../spikes/s5-webview/SOLID2-NOTES.md) before writing interface code: Solid 2 is not Solid 1.

## The Creator and the engine

The page talks to the engine itself (`@uk/engine-client`, port 8011 or the next free one); only audio files go through
Rust, which streams them from the disk. Entering the Creator starts the engine; the app starts it by itself when songs
were still waiting last time (`creator.json`). The queue is asked every 0.7 s while songs are worked on, else every 3 s.
A queue row belongs to the library song with its `song_path`, its `library_chart`, or its session (`.ultrastar-creator`
in the song's folder); without one it is a pending row above the library's.

**While somebody sings** the engine should leave the machine alone: whoever plays songs calls
`desktop.engine.set_singing(app, true)` at the start and `false` at the end (`src-tauri/src/engine.rs`). The queue is
then paused after the step that runs, and the engine gets low priority. A pause of the user's own stays. Nothing calls
it yet except the self-check.

## How a search goes

The page has all songs as a plain array (`songs`). For every change of the search, the filters or the order it asks
`query_songs` once; Rust answers with the order as indexes into that array and the numbers for the filters. One question
at a time, and the newest wins (`src/latest.ts`). A `revision` ties an order to its rows: when the library changes, the
page fetches the rows again before it shows the new order.
