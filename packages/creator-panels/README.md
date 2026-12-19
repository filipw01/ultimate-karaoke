# @uk/creator-panels

> **Status:** Current · **Last updated:** 2026-12-17

The Creator's windows outside the editor as Solid 2 components, after the Creator Tool's Svelte app. They speak to the engine through
`CreatorHost.ask`; nothing here is heard, recorded or timed by the page.

| Component | What it is | Where it goes |
|---|---|---|
| `StartSong` | A window: a `.txt` with its audio, own vocals, or an empty chart | The app's "Create songs" |
| `YouTubeResults` | The list of found videos; each can be seen and heard first | In the app's own window to add songs, in place of its list |
| `YouTubeSearch` | The same with its own field | Where there is no field yet (`StartSong` uses it) |
| `LyricsVersions` | A window: LRCLIB's versions of the lyrics, with their text | A song in the queue whose lyrics are in doubt; "Fix and retry" |
| `UsdbAccount` | The engine's USDB login, for the chart offer in the editor | Settings |
| `SongFormat` | Video quality, MP3 or Ogg | Settings |
| `Storage` | A window: projects, models, leftovers, folders | Opened from Settings |

`npm run demo -w @uk/creator-panels` writes `local/demo.html`: all of them with an engine that only pretends
(`?window=storage&lang=pl&theme=light` opens one at once).

## Mounting

```tsx
import '@uk/editor/style.css';
import '@uk/creator-panels/style.css';
import { Storage } from '@uk/creator-panels';

<Show when={isOpen()}><Storage page={{ t, language: language() }} host={host} open={openSession()} close={() => setIsOpen(false)} /></Show>
```

- The colours and controls are the app's (`tokens.css`, `controls.css`, `layout.css`). The player of a preview is the editor's, so its
  style and its texts have to be there too.
- **`page.t`**: the app's, after it has merged `creator-panels/languages/<code>.json` (keys `create.…`) and the editor's into its own.
- `UsdbAccount` and `SongFormat` have no heading: their names are `create.usdb` and `create.format`, the window's `create.storage`.
- A window is a `dialog` of its own: mount it to open it, take it away in `close`.

### `CreatorHost`

| | |
|---|---|
| `ask(call)` | Makes the call with the engine, which is started if need be. If the answer is 409 with `downloads`, the app asks the user and makes the same call again. Rejects with what went wrong. `CREATOR_CALLS` names the calls |
| `reason(error)` | The text for the user. `null`: they said no to the download themselves, nothing is shown |
| `videoPreview` | The host the editor gets. Left out: results have a picture and no player |
| `openLink(url)`, `openFolder(path)` | Left out: no button |

### Seeing and hearing a video

The app plays it in the hole of the page, as in the editor. The window the preview was opened from would lie between the two, so it is
hidden while the preview is open: `dialog:has(dialog.ukc-preview)`. It works in any `dialog` of the app that has `YouTubeResults` in
it, and nothing has to be done for it.

### What each tells the app

- **`StartSong`**: `opened(session, names)`: there is a chart, open the editor. `queued(session, language)`: it is in the queue.
  `folders` and `folder` as in the window to add songs. A download that no song came from is deleted with its project.
- **`writeEmpty(ask, session, song)`**: an empty chart for a project that is there already, for "Fix and retry".
- **`LyricsVersions`**: `use(version)` with the text. The app queues the song again from the step "lyrics" with
  `settings.lyrics = { source: 'text', text }`, or fills its form with it; `note` says which of the two. `match` is the queue item's `lyrics_match`.
- **`UsdbAccount`**: `ofApp` offers the login the app has already. `use` is for the app's Rust side, so that the password does not come
  into the page.
- **`Storage`**: `open` is the session in the editor, which can't be deleted. `deleted(session)`: look at the queue again.

## What differs from the Creator Tool

- **Storage says what is lost** before a project is deleted: where its song stays in the library, or that its notes are nowhere else.
  The engine never deletes a song's folder. No model can be deleted while a song is being made. The commands for wiping the folders
  by hand are left out: they delete what projects still use.
- **Lyrics**: the text of a version is read before it is taken, and the song of the present lyrics is named when it isn't the one
  asked for.
- The song folder is chosen in the app's Song Sources, not here.

## Tests

`npm test`: the steps with a stand-in engine, and the windows in a headless Chromium (`CHROMIUM` gives its path; without one they
are skipped). The engine's own side (what a deletion removes, what USDB answers) is tested in `creator/backend`.

## Workshop (S5)

Mount `Workshop` in the space below the app's hidden navigation. Supply localized `WorkshopGroup` entries for running, queued, attention and done. Use the existing job ids, selection handler, per-job commands and group actions (pause/continue, fix all, clear). The progress step is zero-based. The view renders as many segments as the job has steps. Use each group's `notice` for idle, deferred or downloading states and file progress.

The left footer takes the host's add actions. Put engine controls, setup, status, settings and search in `settings` on the right. Keep the existing app dialogs for Add, Fix, downloads and imports in the host. Pass open windows as children. The demo shows the package dialogs via `?window=start`, `lyrics` or `storage`; `?calls` shows calls made to the fake host.
