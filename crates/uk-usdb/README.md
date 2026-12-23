# uk-usdb

> **Status:** Current · **Last updated:** 2026-12-24

USDB (usdb.animux.de): login, the song list and its changes, song texts on demand and offline. The stored catalog is in
[`uk-store`](../uk-store/README.md), the file names and the plan of what to download in [`uk-core`](../uk-core/README.md).

**No test asks USDB.** They run against a server on this computer (`fake_site.rs`) that answers with pages like USDB's, or
a client without a network (`fake_client.rs`); the downloader's pace is tested in Tokio's paused time. So the tests say
nothing about the real site: that needs an account and the owner's word.

TLS comes from `uk-http`: rustls with `ring`, so no system library, headers or cmake. It trusts the system's certificates.

## Decisions

| What | How | Why |
|---|---|---|
| A session that ended during a sync | Logs in again and asks for the page once more | The page without songs looks like the end of the list, and the catalog would stay incomplete for good |
| Golden notes | "Yes", "Ja" and "Oui" | The site answers in the account's language |
| Views | Everything but digits is taken out | The same |
| A page that cannot be stored | Ends the sync | It would be marked complete |
| Disconnecting during a sync | Waits until it has stopped | It would write into the emptied catalog |
| Moving the texts to another folder fails | What was moved goes back | One folder has them all |
| A new text under a new name | The old one is deleted first | On file systems that ignore case the new one would be deleted |

The engine reads the same site for itself (`creator/backend/services/usdb.py`), because it also searches and matches songs
there. The two differ: this crate finds a song's row by `tr[data-songid]` and logs in at `/`, the engine by the class
`list_tr1` / `list_tr2` and at `/index.php`. USDB's rating is star images, so the number read here is always 0; nothing uses it.
When the site changes, look at both.

## What the app does

- Runs its own check for the internet and calls `UsdbService::internet_changed`.
- Calls `auto_connect` after the first answer, spawns `UsdbTextDownloader::run`, and gives it the favourites at the start
  and after every change.
- Passes events on: `Online` → `Library::set_usdb_online`, `CatalogChanged` → `Library::refresh_usdb`, `Unreachable` → a
  message (`usdb.offline_toast`, `usdb.offline_toast_detail`), `Changed` → the panel.
- Awaits `disconnect` before somebody logs in with another account.
