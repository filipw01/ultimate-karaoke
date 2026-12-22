# Porting the songbook to `uk-songbook`

> **Status:** Current · **Last updated:** 2026-12-19

One phone page for the whole evening (Phase S, D23). The original server and request handling come from
`src/UltrastarDJ.Infrastructure/Songbook` and the half of the app's `SongbookService` that faces the phones. The rules for
requests, the catalog and the choice of address are in [`uk-core`](../uk-core/PORTING.md), whose rules of the port apply
here too.

**Original port at `ff2053f`**, DJ's branch that is not on its `main` (a provisional decision, see
[the port's status](../../docs/port-status.md)). The phones at `ff2053f` are the commits `de767a5` (`uk-core`) and `47587e4`
(here and in `uk-app`); before them the pages were those of `da8a41b` with the changes not committed there.

## Files

| C# | Rust (`src/`) |
|---|---|
| Phone page | `pages/sofa.html` at `/` and `/sofa`; `opened_page.rs` puts `songbook-search.js`, the words and the catalog's version into it |
| `Songbook/SongbookServer.cs` | `server.rs` (routes, PIN), `catalog.rs` (the packed catalog); `wrong_pins.rs` is new |
| `Songbook/ISongbookBackend.cs` | `backend.rs` |
| `Songbook/CloudflareTunnel.cs` | Not carried over (owner, D12) |
| `Songbook/PreviewClipMaker.cs` | `preview_clips.rs`: makes and keeps the clips |
| `Songbook/PhoneTrack.cs`, `PhoneSongStreams.cs` | `phone_track.rs` (what a song is for a phone, ffmpeg's arguments), `song_streams.rs` (the encoders), `ranges.rs` (byte ranges, files sent as they are) |
| – | `process.rs`: programs at the lowest priority |
| App: `Services/SongbookService.cs`, settings, start, stop, link, addresses | `songbook.rs`, `addresses.rs` |
| App: the same, `GuestTexts` and the list of languages | `phone_texts.rs` |
| App: the same, requests, names in the queue, `party.json` | `request_desk.rs` |
| App: the same, `RunControlActionAsync`: what the page sends, and whether it is in range | `game_command.rs` |
| App: the same, what phones get of the library and the queue, and whether the moment allows a command | `uk-app`, `songbook/`; it runs the commands that are left over through `PartyHost` |

## Routes

| Route | PIN | Answer |
|---|---|---|
| `GET /`, `/sofa` | No | The page, gzipped, with its words in the phone's language; 304 when the phone has it already |
| `GET /api/texts?lang=` | No | The words, in the first language asked for that the app has |
| `GET /api/verify-pin` | Yes | 200, 401 |
| `GET /api/library?v=` | Yes | The catalog, gzipped, to be kept for good: the version is in the address |
| `GET /api/state?client=` | Yes | Now playing, queue, the phone's requests |
| `GET /api/numbers` | Yes | How often each song was sung and its ratings, gzipped: `{ v, songs: { id: [sung, rated, liked, words fit] } }`. Asked again when `numbersVersion` in the state is another one, so the catalog is not |
| `GET /api/words?id=` | Yes | The song's words, `{ lines: [[text, voice]] }`, voice `null`: both; 404 no chart that can be read; 503 not now |
| `GET /api/chorus?id=` | Yes | `{ sec }`: where the preview would start, `null`: nothing says |
| `POST /api/request`, `/api/cancel` | Yes | 200; 404 no such song; 409 refused, with a code; 400 |
| `GET /api/preview?id=` | Yes | About 30 s of MP3, with ranges, kept for an hour; 404 the song has none; 503 not now |
| `GET`, `HEAD /api/audio?id=&player=` | Yes | The whole song as a file with a length and ranges, `no-store`: as it is if every phone plays its kind, else MP3 of a constant bit rate while ffmpeg makes it. Eight encoders at a time, others wait; a jump of the same `player` stops the one before. 404 and 503 as above |
| `POST /api/rate` | Yes | 200; 400; 409 `closed`: not the song that may be rated now |
| `GET /api/rating?id=` | Yes | How many rated it and the stars |
| `POST /api/background` | Yes | 204, 400 |
| `GET /api/controls`, `POST /api/control` | Yes | Playback, queue, singers and controls. A refused command returns 409 and a code |
| `GET /api/tonight` | Yes | The open session's results |
| `POST /api/evening` | Yes | `{ action: "end" }`: empties names, microphones, queue and requests, ends the open session and gives its summary (`null`: nothing was sung); 409 with a code: `in_song`, `failed` |
| `POST /api/singers`, `/api/queue`, `/api/mics` | Yes | Change singers, queue a song or hand over a microphone |
| `POST /api/make`, `/api/room` | Yes | Workshop and room settings |

The PIN comes as `?pin=` or in `X-Pin`; the first counts. Every route that asks for it can also answer 429 with
`Retry-After` in seconds: this address sent too many wrong PINs.

## Tests

All of DJ's are ported but `CloudflareTunnelTests` (1): `PhoneTrackTests` (5), `PreviewClipMakerTests` (8),
`SongbookAudioEndpointTests` (6), `SongbookPreviewEndpointTests` (4) and `SongbookServerRatingTests` (4). Those that make
sound need `ffmpeg` and are skipped without it. The rest is new, over real HTTP on a port the system picks.
`sofa_page_tests` reads every address, field, text and command out of the pages' JavaScript and checks the server has it, and `sofa_check.py` and `parts_check.py` use the page in a headless browser. In some
tests `ffmpeg` is a shell script (`tests/songbook/programs/`); they run on Linux and macOS only.

## Different on purpose

| What | C# | Here | Why |
|---|---|---|---|
| A new install | Not started; public link chosen | Starts with the app; PIN off in both | The owner's choice (D12) |
| The public link (`cloudflared`) | Guests come over the internet instead of the Wi-Fi | Not carried over: no program, setting, text or address for it. `sofa.html` is without it too | The owner's choice (D12) |
| Wrong PINs | As many as one likes: all 10,000 in minutes | Four different ones per address are free. The fifth waits 30 s, each further one twice as long, up to 30 min; all 10,000 from one address take more than 200 days. While it waits, the right PIN gets 429 too. Forgotten after 6 h, after the right PIN, with a new PIN and with a restart; never on disk | The PIN guards every phone command (D19). A guest who mistypes twice notices nothing |
| Languages of the phones | 13 | English and Polish; a phone that asks for another gets English | The owner's choice (D14) |
| The library's version | Counts from 1 at each start | From the current time (`LibraryVersion`) | Phones keep `/api/library?v=1` for a year, so on the Wi-Fi they could show last week's library |
| Whether requests are open, library version, session | In the app's answers | Added by the songbook | It knows them; the app cannot get them wrong |
| Requests closed, for a song that is gone | "Gone" | "Closed" | Follows from that |
| The catalog for a new version | Built once per phone that asks meanwhile | Built once | Every phone asks within five seconds |
| PIN and body both wrong | 400 | 401 | – |
| "This Mac" in the texts | On every system | "This computer" | The app runs on Windows and Linux too |
| A changed port while it runs | Shown in the addresses at once | Shown from the next start | The old one is still the right one |
| Names of kept clips, tags of whole songs | From SHA-256 | From FNV-1a (128 bits) and the standard hasher | Nobody attacks them; one dependency less |
| A row of the queue on the phone | Named by its song | Named by its entry | A song may be queued twice |
| Bridges of virtual machines and containers (Linux) | Count as Ethernet | Come last | They are not where the phones are |
