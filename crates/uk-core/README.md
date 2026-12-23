# uk-core

> **Status:** Current · **Last updated:** 2026-12-24

The rules of the app, without files, network, clock, threads or devices: songs and their charts, search, points, the queue,
players, timing, history, and what the game view is told. Saving is in [`uk-store`](../uk-store/README.md).

Run: `cargo test` and `cargo clippy --all-targets` in `crates/`. The corpus test reads every `.txt` below
`$ULTRASTAR_SONGS` and is skipped without it. `chart_fixtures_tests` reads the charts of
[`fixtures/charts`](../../fixtures/charts/README.md), as the engine and the editor do.

## How it is made

- **No clock, ids or files.** `now` and new ids are arguments. `FileExistence`, `SettingsStore`, `SongRepository`,
  `LoadFailureStore`, `UsdbClient` and `UsdbCatalog` are traits; storing returns `Result`, and an error while a page of the
  USDB list is stored ends the fetch.
- **The parser takes text**, which `chart_text::decode` makes of a file's bytes. It reads what the engine's `decode_chart`
  reads: UTF-8, UTF-16 with and without a mark, Windows-1252, CR line ends.
- **`SongOrder`** keeps the library's order between queries, so a key press filters and does not sort. Its answers are those
  of `SongQuery::apply`.
- **`GameScreens`** is the game as one object without clock or thread. The core counts the 3-2-1, not the view. Every judged
  beat is kept until the next tick for the view, so none is lost.
- **Skipping ahead** corrects score and maximum at once. `GameScreens::skip` is told before the player seeks.
- **No events.** `Playlist` has a `revision()`.
- **`PlaybackState::after`** is the state machine as one function. Its comments say what stays with the caller: unload first
  when a load replaces a song, rewind before leaving `Score`, refuse Play while busy, ignore a late end of file.
- **`Text`** knows `{n}`, `N`, `F` and patterns like `0.#` for numbers. Pass dates and durations as finished text.
- **Settings are JSON** in camelCase, enums by name (spelled exactly), nulls left out; missing fields get their defaults.

## Decisions

| What | How | Why |
|---|---|---|
| Order of what a search finds | The best hits first (`Hit`): title or artist is the query, starts with it, a word starts with it, in the middle, with a typo; the chosen sort inside each | Owner, 2026-12-23; `fixtures/song-search.json` tests this and `songbook-search.js` |
| `LyricLine.start_beat` of the second voice's first line | 0 | As the chart fixtures expect; not the last line break of the first voice |
| `Note::end_beat` with absurd numbers | Saturates | No panic on a broken file |
| A note with a negative length | Counts as 0 beats for the points | The same |
| USDB file name cut inside an emoji | Cut before it | A valid name; files are found by their id |
| `SongMarks::all` | By song id | The same order in every file written |
| `#VIDEO` named `.divx` | A video | AVI files under their codec's name; some charts name them |

## The game view in the app

One `GameScreens` behind a lock. After every call send what `take_messages` gives, in its order.

| When | Call |
|---|---|
| The page's game view is ready (also after a reload) | `tell_everything`: during the scores they come again too |
| Players, microphones, names | `set_players` with everyone who has a microphone, `set_singers` with `duet_voices::singers` and `latency_model::mic_delay` |
| Song loading starts / is ready | `unload`, then `load`, and set the player to `speed()` |
| Home, Play from `Score` | Rewind the media first, then `home`, `play` |
| Every 16 ms during countdown and song | `advance` with the clock and, per player, the pitch and `mic_activity::level` |
| → `StartSong` | `set_singers` again (delays are fresh), start microphones and media at `speed()`, then `start` |
| → `SetSpeed(x)`, or `Some(x)` from `set_speed` / `set_speed_round` | Set the player's speed |
| "+10 s", "Skip to lyrics", the progress line dragged forward | `skip(reading, clock + SKIP_STEP_SEC)`, `skip(reading, lyrics_skip_target(reading)?)`, `skip(reading, sec)`; seek the player to what it answers |
| → `StopSong`, the player's end of file, or Stop | `stop`, then stop media and microphones |
| First video frame, video gone | `set_has_video` |
| The songbook starts, stops, gets another address or PIN | `set_songbook` with `SongbookCode::new(guest_url, pin)` |
| Settings | `set_settings(app_document.screen_settings())` |

## Odd, and known

- After a speed round the score screen says the speed of its last moment ("Sung at 1.49×").
- A pass judges only the beat of that moment. If the app does not get to run for longer than a beat, the beats between are
  not judged.
- `song_validator` wants a space after the note type; the parser also reads a tab there. A chart with only tabs is
  therefore "without notes" for the validator.
- A `P3` track's notes stay with the singer before it; the last of `#MP3`/`#AUDIO` and `#P1`/`#DUETSINGERP1` wins; headers
  after a blank line are not read. [`fixtures/charts`](../../fixtures/charts/README.md) has the full list.
