# uk-songbook

> **Status:** Current · **Last updated:** 2026-12-24

The server for the phones: one page for the whole evening (D23), its routes, the PIN, clips and whole songs as sound. The
rules for requests, the catalog and the choice of address are in [`uk-core`](../uk-core/README.md); what phones get of the
library and the queue, and whether the moment allows a command, is in [`uk-app`](../uk-app/README.md#the-songbook).

The page is `pages/sofa.html`, at `/` and `/sofa`; `opened_page.rs` puts `songbook-search.js`, the words and the catalog's
version into it.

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

Over real HTTP, on a port the system picks. Those that make sound need `ffmpeg` and are skipped without it. `sofa_page_tests`
reads every address, field, text and command out of the page's JavaScript and checks the server has it, and `sofa_check.py` and
`parts_check.py` use the page in a headless browser. In some tests `ffmpeg` is a shell script (`tests/songbook/programs/`); they
run on Linux and macOS only.

## Decisions

| What | How | Why |
|---|---|---|
| A new install | Starts with the app, PIN off | The owner's choice (D12) |
| Guests over the internet | Not offered: phones are in the same Wi-Fi | The owner's choice (D12) |
| Wrong PINs | Four different ones per address are free. The fifth waits 30 s, each further one twice as long, up to 30 min; all 10,000 from one address take more than 200 days. While it waits, the right PIN gets 429 too. Forgotten after 6 h, after the right PIN, with a new PIN and with a restart; never on disk | The PIN guards every phone command (D19). A guest who mistypes twice notices nothing |
| Languages of the phones | English and Polish; a phone that asks for another gets English | The owner's choice (D14) |
| The library's version | From the current time (`LibraryVersion`) | Phones keep `/api/library?v=…` for good: a count from 1 at each start would show last week's library |
| Whether requests are open, library version, session | Added by the songbook | It knows them; the app cannot get them wrong |
| Requests closed, for a song that is gone | "Closed" | Follows from that |
| The catalog for a new version | Built once | Every phone asks within five seconds |
| A changed port while it runs | Shown from the next start | The old one is still the right one |
| Names of kept clips, tags of whole songs | From FNV-1a (128 bits) and the standard hasher | Nobody attacks them; one dependency less |
| A row of the queue on the phone | Named by its entry, not its song | A song may be queued twice |
| Bridges of virtual machines and containers (Linux) | Come last among the addresses | They are not where the phones are |
| ffmpeg | At the lowest priority (`process.rs`) | The game goes first |
