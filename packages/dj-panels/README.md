# Songbook and singing sessions

The desktop still imports these views from `@uk/dj-panels`. The settings window, microphone and output controls live in `@uk/sofa`. The panels use the app's controls, tokens and language keys.

Run `npm run build` for the type checks and `npm test` for the light tests. Run `npm run test:browser` and `npm run demo` under the repository's heavy-job wrapper. The standalone demo in `local/demo.html` accepts `?panel=songbook` or `?panel=sessions` and `&lang=pl`.

## The Songbook panel

A panel titled `TITLES.songbook`. After every `SongbookNews::Changed` the app puts the
[`SongbookView`](src/songbook-host.ts) together from `SongbookService`:

| Part | From |
|---|---|
| `status` | `songbook().status()` as it is |
| `urls` | `songbook().urls()` |
| `qr` | `code()`: its `qr`. The page only draws the squares |
| `isCodeFullScreen` | The stage's switch, also for a click on the code in the game (`isCodeAt` of `@uk/game-view`) |

- `SongbookHost` has the functions of `uk_songbook::Songbook`, one to one. `start` need not reject when the server does not start:
  the panel shows `status.error`.
- **The code full screen**: while the switch is on (`setCodeFullScreen`) the app puts `<FullScreenCode page qr url pin close />` over its
  whole window, the game included; any key or click closes it. The switch goes off before a song's countdown and with the songbook.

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

- A summary and a chart are what was asked when they opened; a song that ends meanwhile is not in them.
- `window.openSummary` is also called after the session ended, `endSession` says which one that was.
- **Dates**: the texts hold .NET formats (`{0:d MMM yyyy, HH:mm}`, `{0:m\:ss}`) and get ms since 1970, or seconds. The app's `t` gives
  them to `formatTime` of this package.
- The lines are drawn by [score-chart.ts](src/score-chart.ts), with eight colours. Who is drawn keeps their colour.
