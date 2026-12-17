# Porting the songbook to `uk-songbook`

> **Status:** Current · **Last updated:** 2026-12-17

The pages guests and the DJ open on their phones, the server behind them, its public link, and the guests' requests. From
`src/UltrastarDJ.Infrastructure/Songbook` and the half of the app's `SongbookService` that faces the phones. The rules for
requests, the catalog and the choice of address are in [`uk-core`](../uk-core/PORTING.md), whose rules of the port apply
here too.

Ported from the DJ checkout as it was on 2026-12-16: commit `da8a41b` **and the changes not committed there** (background
music for guests, listening on the phone, `phone.js`).

**The DJ's page also has what a round is at `ff2053f`** (hiding lyrics, speed round, difficulty per player, skipping ahead;
a provisional decision, see [the port's status](../../docs/port-status.md)). Of that page at `ff2053f`, the search by field,
the history's card and the rest are not here.

## Files

| C# | Rust (`src/`) |
|---|---|
| `Songbook/songbook.html`, `songbook-dj.html`, `phone.js` | `pages/`, the same; in `songbook-dj.html` the round's controls are those of `ff2053f` |
| `Songbook/SongbookServer.cs` | `server.rs` (routes, PIN), `catalog.rs` (the packed catalog) |
| `Songbook/ISongbookBackend.cs` | `backend.rs` |
| `Songbook/CloudflareTunnel.cs` | `tunnel.rs` |
| `Songbook/PhoneAudioSource.cs` | `phone_audio.rs` |
| App: `Services/SongbookService.cs`, settings, start, stop, link, addresses | `songbook.rs`, `addresses.rs` |
| App: the same, `GuestTexts` and the list of languages | `phone_texts.rs` |
| App: the same, requests, names in the queue, `party.json` | `request_desk.rs` |
| App: the same, `RunDjActionAsync`: what the page sends, and whether it is in range | `dj_command.rs` |
| App: the same, what guests and the DJ's phone get of the library and the queue, and whether the moment allows a command | `uk-app`, `songbook/`; it runs the commands that are left over through `PartyHost` |

## Routes

| Route | PIN | Answer |
|---|---|---|
| `GET /`, `/phone.js` | No | The page |
| `GET /dj` | No | The page; 404 with the public link |
| `GET /api/texts?lang=` | No | The words, in the first language asked for that the app has |
| `GET /api/verify-pin` | Yes | 200, 401 |
| `GET /api/library?v=` | Yes | The catalog, gzipped, to be kept for good: the version is in the address |
| `GET /api/state?client=` | Yes | Now playing, queue, the phone's requests |
| `POST /api/request`, `/api/cancel` | Yes | 200; 404 no such song; 409 refused, with a code; 400 |
| `GET /api/audio?id=` | Yes | MP3 while ffmpeg makes it, `no-store`; eight phones at a time, others wait; 404 |
| `POST /api/background` | Yes | 204, 400 |
| `GET /api/dj/verify-pin` | Yes | 200, 401; 404 with the public link |
| `GET /api/dj/state`, `POST /api/dj/action` | Yes | `no-store`; 409 with the reason; 401 with the public link, PIN or not |

The PIN comes as `?pin=` or in `X-Pin`; the first counts.

## Tests

`CloudflareTunnelTests.cs` (1) and `PhoneAudioSourceTests.cs` (2) are ported. The rest is new, over real HTTP on a port the
system picks. `pages_tests` reads every address, field, text and command out of the pages' JavaScript and checks the
server has it. `cloudflared` and `ffmpeg` are shell scripts (`tests/songbook/programs/`), so those tests run on Linux and
macOS only. **No test opens a real link.**

## Different on purpose

| What | C# | Here | Why |
|---|---|---|---|
| The library's version | Counts from 1 at each start | From the current time (`LibraryVersion`) | Phones keep `/api/library?v=1` for a year, so on the Wi-Fi they could show last week's library |
| The DJ page's texts "guest.…" | Served only without "guest." | With and without | The page asks for `guest.title`, `guest.pin_ask`, `guest.pin_join` and `guest.search` as they are, and showed them in English |
| Whether requests are open, library version, session, DJ page open | In the app's answers | Added by the songbook | It knows them; the app cannot get them wrong |
| Requests closed, for a song that is gone | "Gone" | "Closed" | Follows from that |
| The catalog for a new version | Built once per phone that asks meanwhile | Built once | Every phone asks within five seconds |
| PIN and body both wrong | 400 | 401 | – |
| "This Mac" in the texts | On every system | "This computer" | The app runs on Windows and Linux too |
| A changed port while it runs | Shown in the addresses at once | Shown from the next start | The old one is still the right one |
| `cloudflared` forwards to | `localhost` | `127.0.0.1` | The only address the server listens on |
| Starting with the public link | Returns when the link is there or failed | Returns when the server runs; `PublicLink` tells the rest | – |
| A row of the queue on the DJ's phone | Named by its song | Named by its entry | A song may be queued twice |
| Bridges of virtual machines and containers (Linux) | Count as Ethernet | Come last | They are not where the phones are |
