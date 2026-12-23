# The desktop app

One window for singing and for making songs: Tauri 2, SolidJS 2 and Rust. Rust keeps the library, the settings and the engine;
the page draws. What is built: the main window in English and Polish and two themes, the library, the evening's bookkeeping
(singing queue, players, guest requests, who sings, USDB, settings) and the Creator (adding songs, the processing queue,
Fix and retry, downloads, the editor), the game with its player card, microphones and outputs, the preview, the
songbook for the guests' phones, singing sessions with their scores, and yt-dlp for YouTube songs.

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
| `--check-part evening`, `creator`, `editor` or `real` | With `--check`: an evening of singing, the Creator with invented work, the editor, or one song with the real engine (see Test) |
| `--check-sound` | With `--check`: the sound starts too, without the background music. Set both outputs to gain 0 first (`settings/outputs.json`) |
| `--check-seconds <n>` | With `--check`: when it gives up, instead of 170 |
| `--usdb-url <url>` | Another server than the real USDB site. Every check uses it: none may ask the real one |
| `--engine-idle-seconds <n>` | Stop an engine without work after this time, instead of 180 |
| `--memory-gb <n>` | Behave as a computer with this much memory |
| `--export-bindings` | Write `src/bindings.ts` from the Rust commands (`npm run bindings`) |

Without `--data-dir` the app opens your own settings and signs in to USDB by itself: use it for anything that is a test.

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

The evening's check runs twice on one data folder, against an invented USDB (port 8033, password `sesame`). The first
run adds players, queues songs, reorders, accepts a request, plays songs in a session, opens the panels and syncs; the second
finds everything still there. In the invisible session PipeWire is found with `PIPEWIRE_RUNTIME_DIR=/run/user/$(id -u)`:

```sh
tools/evening-songs.py local/evening-songs
python3 tools/fake-usdb/main.py &
tools/nested.sh src-tauri/target/release/ultimate-karaoke --data-dir local/data-evening --songs local/evening-songs \
  --engine-folder /nowhere --usdb-url http://127.0.0.1:8033 --check local/check-evening-1 --check-part evening \
  --check-sound --check-seconds 300
# The same again without --songs, with --check local/check-evening-2; then stop the invented USDB
```

`--check-part editor` opens, changes and saves drafts with the real engine. Give it a copy of songs, never the originals.

Two checks protect a collection: nothing but the edit may change. Both work on copies, with the real engine and without its
models, and both belong before a release and after every change to how songs are saved.

- `tools/editor-check.sh` goes through the window with a few songs: open, look, leave; then one note up; then both again after
  an import of the projects, and for a song that the engine made. It compares checksums and charts (`tools/chart-diff.py`).
- `tools/every-chart.sh <songs> <work folder>` does the second part for every chart of a collection, without a window and with
  the editor's own code. About 5 minutes for 666 songs. Run it without a network.

`tools/between-check.sh <program> <work folder>`: the TV between songs. The music line with the mouse and Tab, how loud it is, the
rating columns, the singing sessions, and an evening ended by hand with its summary. With `AWAKE=<minutes>`: one song, then
nobody touches anything, and what KDE's PowerDevil holds for the app is written down. With `NAMES=new`: a start with four names of
tonight, of which one is removed before the evening is ended; `NAMES=old`: with names of another day, which are gone.

`tools/phones-check.sh <program> <work folder>`: the songbook's phones against the app, silent and with invented songs. The
host's phone gets in without a PIN, then only with the right one, starts a session, loads and plays; a guest's rates the song.
`tools/phone.py` is both phones.

`--check-part download` fetches yt-dlp and QuickJS (45 MB) with the real engine after the question, and searches YouTube once.
Not for a loop.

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
| `src-tauri/src/party.rs` | Queue, players, who sings and the round: state and its document |
| `src-tauri/src/sound.rs`, `on_news.rs` | Starts everything that is heard (`uk-app`); passes on what it says, on a thread of its own |
| `src-tauri/src/player.rs`, `audio.rs`, `editor_sound.rs` | The player card and the preview; microphones and outputs; the editor's sound |
| `src-tauri/src/stage.rs`, `loading.rs` | Changes of the party; a song on its way to the stage, and why it failed |
| `src-tauri/src/songbook.rs`, `history.rs`, `youtube.rs` | The guests' phones; sessions, scores and ratings; yt-dlp |
| `src-tauri/src/game/` | The game in the window: its video, notes and scores |
| `src-tauri/src/usdb.rs`, `usdb_commands.rs` | USDB over `uk-usdb`: login, sync, song texts on demand |
| `src-tauri/src/diagnostics.rs`, `src/fault.tsx` | The log's other half: faults of the core and the page ("Something went wrong"), a page that no longer answers, crash reports |
| `src-tauri/src/mirrors.rs` | Types of the crates as the page gets them |
| `src-tauri/src/commands.rs` | What the page can ask for |
| `src/bindings.ts` | Generated; a test fails when it is out of date |
| `src-tauri/src/creator.rs` | Audio files from the disk to the engine, and what the Creator remembers |
| `src/library/`, `src/panels/`, `src/party/`, `src/creator/` | The screens |
| `src/sound/`, `src/game/` | What is heard and shown, as the panels of `@uk/sofa` need it |
| `src/creator/jobs.ts` | The engine's queue as the table shows it: pure and tested |
| `src/creator/state.ts` | Asks the queue, merges it with the library, and everything that can be done with it |
| `src/creator/panels.tsx` | What `@uk/creator-panels` (own files, YouTube results, LRCLIB, song format, USDB, storage) needs from the app, and where it is mounted |
| `src/check*.ts` | The self-checks |
| `src/shortcuts.ts` | All keys. The web view's window handles them, never GTK |
| `src/styles/tokens.css` | All colours and sizes |
| `../../languages/` | All texts. A new one goes into both files, sorted; its key is checked by the compiler |

Read [`SOLID2-NOTES.md`](../../spikes/s5-webview/SOLID2-NOTES.md) before writing interface code: Solid 2 is not Solid 1.

## The Creator and the engine

The page talks to the engine itself (`@uk/engine-client`, port 8011 or the next free one); only audio files go through
Rust, which streams them from the disk. Entering the Creator starts the engine; the app starts it by itself when songs
were still waiting last time (`creator.json`). The queue is asked every 0.7 s while songs are worked on, else every 3 s.
A queue row belongs to the library song with its `song_path`, its `library_chart`, or its session (`.ultimate-karaoke`
in the song's folder); without one it is a pending row above the library's.

**The engine does not stay without a reason.** Once loaded, its models keep their memory. So an engine with nothing
waiting or running, not paused, not started by hand and with the page outside the Creator is stopped after three minutes
(`IDLE` in `engine.rs`); entering the Creator starts it again.

**While somebody sings** it leaves the machine alone. `stage.rs` calls `engine.set_singing(app, true)` at the start and
`false` at the end. An idle engine is stopped at once; a working one is paused after the step that runs, gets low
priority and gives back the memory it can. A pause of the user's own stays.

## How a search goes

The page has all songs as a plain array (`songs`). For every change of the search, the filters or the order it asks
`query_songs` once; Rust answers with the order as indexes into that array and the numbers for the filters. One question
at a time, and the newest wins (`src/latest.ts`). A `revision` ties an order to its rows: when the library changes, the
page fetches the rows again before it shows the new order.

## Downloads

The app starts the engine with `--ask-before-downloads`: it fetches nothing that nobody said yes to. Queueing songs is the
yes to the list shown above the button (`src/creator/downloads.tsx`); anything else that needs a download, such as a
YouTube search or a button of the editor, opens the question in `src/creator/fetching.tsx`. A song whose downloads are on
their way waits and goes on by itself. The yes is not remembered over a restart: then the song stands under "Needs
attention". `tools/fake-engine` with `UK_FAKE_SETUP=1` has none of the downloads at first and fetches them from nowhere.

## Projects from another data folder

Settings, "Import projects…" (`src/creator/import-projects.tsx`): the engine lists the projects of another data folder and
copies the chosen ones one by one. The folder is chosen by hand: the `creator` folder of another data folder. The app shows only songs of the library or
of the queue, so a chart that was never saved is written to the chosen song folder, and an unfinished project is queued.

## Open

- **A package and updates of the app**: the plan's phase 7. `bundle` is off in `tauri.conf.json`.
- **Windows and macOS**: the code compiles there and was never run. No picture under the page yet
  ([what to build and run first](../../crates/uk-video-layer/README.md#what-to-build-and-run-first)), no name for macOS's
  default output, no menu for macOS.
- **With real things**: receivers that drop out, two dongles of one model, the sound of the monitor, phones other than made-up
  ones, and by eye and ear whether flash and click of the sync test meet, once for each kind of speaker.
