# Porting `UltrastarDJ.Infrastructure/Usdb` to `uk-usdb`

> **Status:** Current · **Last updated:** 2026-12-16

USDB (usdb.animux.de): login, the song list and its changes, song texts on demand and offline. From
`src/UltrastarDJ.Infrastructure/Usdb` and the app's three USDB services. The stored catalog is in
[`uk-store`](../uk-store/PORTING.md), the file names and the plan of what to download in
[`uk-core`](../uk-core/PORTING.md), whose rules of the port apply here too.

**No test asks USDB.** They run against a server on this computer (`fake_site.rs`) that answers with pages like USDB's, or
a client without a network (`fake_client.rs`); the downloader's pace is tested in Tokio's paused time. So the crate has
never spoken to the real site: that needs an account and the owner's word.

## Files

| C# | Rust (`src/`) |
|---|---|
| `Usdb/UsdbHtml.cs` | `html.rs` |
| `Usdb/UsdbClient.cs` | `client.rs` |
| App: `Services/UsdbTextStore.cs` | `text_store.rs`, `file_move.rs` |
| App: `Services/UsdbTextDownloader.cs` | `text_downloader.rs` |
| App: `Services/UsdbService.cs` | `service.rs`, `status.rs` |
| App: `Services/ConnectivityService.cs` | Not ported, see below |

TLS comes from `uk-http`: rustls with `ring`, so no system library, headers or cmake. It trusts the system's certificates.

## Tests

`UsdbTests.cs` has 9: 7 are here (`html_tests`, `client_tests`), the 2 about storage in `uk-store`. The other tests are
new; C# has none for the service, the texts and the downloader.

## Different on purpose

| What | C# | Here | Why |
|---|---|---|---|
| A session that ended during a sync | The page without songs counts as the end of the list, and the full sync as done | Logs in again and asks for the page once more | As the Creator Tool does; the catalog would stay incomplete for good |
| Golden notes | "Yes" | Also "Ja" and "Oui" | The site answers in the account's language |
| Views | Commas taken out | Everything but digits | Same |
| A page that cannot be stored | – | Ends the sync | It would be marked complete |
| Disconnecting during a sync | The sync goes on for a while | Waits until it has stopped | It would write into the emptied catalog |
| Moving the texts to another folder | What was moved stays there when it fails | Goes back | One folder has them all |
| A new text under a new name | Written, then the old one deleted | The old one first | On file systems that ignore case the new one was deleted |

## USDB as Ultrastar DJ and as the Creator Tool read it

Both read the same list (`creator/backend/services/usdb.py`), and not in the same way. This crate follows DJ except where
the table above says so.

| What | Ultrastar DJ | Creator Tool |
|---|---|---|
| A song's row | `tr[data-songid]` | Class `list_tr1` / `list_tr2` |
| First column | Called the id (not read, the id is in the attribute) | The audio sample |
| Rating | A number in the cell | Star images. DJ's number is then always 0; nothing uses it |
| Spaces and tags in a cell | Trimmed | Tags become spaces, runs of spaces one |
| Login | Posted to `/` | Posted to `/index.php` |
| Time limit | 30 s | 15 s |
| Session ended | Not noticed | Logs in again |
| Search and matching a song | – | Yes; not here, the engine keeps it |

## What the app does

- Runs its own check for the internet and calls `UsdbService::internet_changed`. DJ's `ConnectivityService` asks
  `https://www.youtube.com/generate_204` every 15 s online and every 3 s offline, and believes "offline" after two more
  tries 2 s apart.
- Calls `auto_connect` after the first answer, spawns `UsdbTextDownloader::run`, and gives it the favourites at the start
  and after every change.
- Passes events on: `Online` → `Library::set_usdb_online`, `CatalogChanged` → `Library::refresh_usdb`, `Unreachable` → a
  message (`usdb.offline_toast`, `usdb.offline_toast_detail`), `Changed` → the panel.
- Awaits `disconnect` before it lets the DJ log in as someone else.
