# uk-songbook

> **Status:** Current · **Last updated:** 2026-12-24

The server for the phones: one page for the whole evening (D23), its routes, the PIN, clips and whole songs as sound. The
rules for requests, the catalog and the choice of address are in [`uk-core`](../uk-core/README.md); what phones get of the
library and the queue, and whether the moment allows a command, is in [`uk-app`](../uk-app/README.md#the-songbook).

The page is joined from its parts by `pages/sofa.rs`, at `/` and `/sofa`; `opened_page.rs` puts `songbook-search.js`, the
words and the catalog's version into it and leaves out indents, empty lines, comments that have their lines to themselves, the
style sheet's blanks, and the English in the HTML where the phone's own words take its place. Of the app's own words a phone
gets only those it can show (`phone_texts.rs`).

## Routes

| Route | PIN | Answer |
|---|---|---|
| `GET /`, `/sofa` | No | The page, gzipped, with its words in the phone's language; 304 when the phone has it already |
| `GET /fonts/figtree.woff2`, `figtree-ext`, `bricolage`, `bricolage-ext` | No | The page's letters, to be kept for good: another version needs another name |
| `GET /api/texts?lang=` | No | The words, in the first language asked for that the app has |
| `GET /api/verify-pin` | Yes | 200, 401 |
| `GET /api/library?v=` | Yes | The catalog, gzipped, to be kept for good: the version is in the address |
| `GET /api/state?client=` | Yes | Now playing, queue, the phone's requests. Like the controls and tonight's results gzipped if the phone takes that |
| `GET /api/numbers` | Yes | How often each song was sung and its ratings, gzipped: `{ v, songs: { id: [sung, rated, liked, words fit] } }`. Asked again when `numbersVersion` in the state is another one, so the catalog is not |
| `GET /api/words?id=` | Yes | The song's words, `{ lines: [[text, voice]] }`, voice `null`: both; 404 no chart that can be read; 503 not now |
| `GET /api/cover?id=&v=&w=` | Yes | A song's cover as a JPEG, see [below](#covers) |
| `GET /api/cover-color?id=&v=` | Yes | `{ color }`, see [below](#covers) |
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
| `POST /api/singers`, `/api/mics` | Yes | Change singers or hand over a microphone |
| `POST /api/queue` | Yes | A song joins the queue, gets other singers or leaves it, see [below](#the-queue) |
| `POST /api/make`, `/api/room` | Yes | Workshop and room settings |

The PIN comes as `?pin=` or in `X-Pin`; the first counts. Every route that asks for it can also answer 429 with
`Retry-After` in seconds: this address sent too many wrong PINs.

## What the phone page is built on

### Covers

A row of the catalog has the cover's tag as its 11th element: `"9f2c01ab"`, or `null` for a song without one, for which the page
asks nothing. The tag is another one when the picture's file is another one.

- `GET /api/cover?id=<song>&v=<tag>&w=160` (or `640`): a JPEG at most that wide, never enlarged, in its own proportions. The PIN
  as `?pin=` works, for `<img src>`. With the present tag it is kept for good (`private, max-age=31536000, immutable`); with an
  old one or none the present cover comes, `no-store`.
- `GET /api/cover-color?id=<song>&v=<tag>`: `{ "color": "#7a2b3c" }`, the cover's main colour, darkened until white text on it has
  a contrast of at least 4.5. Kept like the cover. It is not in the catalog, as it is known only once the cover was made.
- 404: no such song, no cover, or a file that is no picture or too large (over 40 MB or 50 megapixels). Such a file still has a tag
  in the catalog until somebody asks: show what a song without a cover shows. 503: not now. 400: another `w`, or no `id`.

Covers are made one at a time at the lowest priority, about 15 in a second the first time. Requests a phone gives up are not made. A
phone has about six connections to the server: ask for at most three covers at once, so that taps and polls do not wait.

### The queue

`POST /api/queue`, always with `client`. A song's place in the queue has an id of its own; it is a string.

| Body | Answer |
|---|---|
| `{ action: "add", songId, singers, next, client }` | 200 `{ "id": "12" }`: the new entry; 404 the song is gone; 409 `{ message }` with a code: `unknown_singer\|Ania`, `unknown_mic\|3`, `singers` |
| `{ action: "singers", songId: <entry>, singers, client }` | 200; 404, 409 as above |
| `{ action: "remove", songId: <entry>, client }` | 200 `{ "removed": true }`; `false`: it was gone already, or is being sung. For Undo |

`POST /api/control` also has, with an entry's id as `songId`:

- `{ action: "move-next", songId }`: to the top.
- `{ action: "move-to", songId, before: <entry> }`: in front of that one; `before` `null` or left out: to the end. 409
  `transport.gone`: one of the two is no longer in the queue.
- `{ action: "remove-queue", songId }`: as before, now also for the song that waits on the stage.

### Start, "Sing now" and taking a start back

`GET /api/state` and `GET /api/controls` have `start`: `{ "id": "3", "cancelMs": 2100 }` while a song counts down, else `null`. So
every phone can show "Cancel" for as long as it works. The answer to `play` and `sing-now` has it as well.

- `{ action: "sing-now", songId: <entry>, confirmBlacklisted }`: loads the entry and starts it. It answers when the countdown
  runs, which takes as long as loading: `{ ok: true, message: null, start }`. 409 with a `code`: `in_song` (one is counted down, sung
  or paused), `loading` (another phone's "Sing now" is on its way), `other_song` (another song was chosen meanwhile),
  `transport.gone`, `library.blacklisted_tip` (ask, then send `confirmBlacklisted: true`), else words to show as they are.
- `{ action: "cancel-start", startId: <start.id> }`: 200 `{ ok: true, message: null }`. The song is first in the queue again, with
  the same entry id and its singers, and waits on the stage. Nothing is written to the history. A second phone that takes the same
  start back gets 200 too. 409 `too_late`: the song runs, or this is not the start that counts down now, so a late tap never
  stops another start. The TV does not start a song that was taken back by itself: somebody presses Start.

`GET /api/controls` has `onStage`: `{ "songId": "…", "entryId": "12" }` for the song that is loaded, counted down, sung, paused or
whose scores are shown, else `null`. `entryId` works for `singers` and `remove` while the song waits. A song that waits on the
stage because it is first in the queue is in `queue` too, under the same id. `singers` has the singers of `entryId` as well.

### The evening

- `idleSec` in `GET /api/state`: whole seconds since the last song of the open evening ended, however it ended. `null`: a song
  is counted down, sung or paused, or nothing was sung this evening. A start that was taken back changes nothing.
- `afterThis` in `GET /api/state`: while a song runs, the plan of the first song in the queue in the shape of `next`, with the
  microphones as they will be when the song is over ("take Green", "keep Green", "Kuba passes Green"). `mayStart` is always
  `false`. `null` between songs and with an empty queue. It follows the queue, so it may still change.
- "Not sung yet": a song of the catalog that is missing in `/api/numbers` or has 0 as its first number. "Sung often here": the
  highest first numbers. Both count what was ever sung on this computer; no other request is needed.
- "Sung tonight": `/api/tonight` is enough. `songs` is in the order they were sung, each with `songId` (to add it again) and
  `singers[]` with `name`, `score` and `share`. "Only mine": the songs with a singer whose `name` is `me` of the state. `singers`
  has each one's songs, average and best. Songs sung before somebody changed their name stay under the old one.

## Tests

Over real HTTP, on a port the system picks. Those that make sound need `ffmpeg` and are skipped without it. `sofa_page_tests`
reads every address, field, text and command out of the page's JavaScript and checks the server has it. The page is used in a headless
browser by the checks in `tools/`; `tools/phone_functions.md` says which one does what a phone can do. In some tests `ffmpeg` is
a shell script (`tests/songbook/programs/`); they run on Linux and macOS only.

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
| Covers for phones | Made with ffmpeg in two widths, kept in `cache/covers`, 200 MB at most, those not used longest go first | No image library: ffmpeg is there for the clips |
| Whose cover | Only the file the song names as its cover: no YouTube picture, no background | Phones may have no internet |
| The page a phone gets | Packed with zopfli beside, once per language and version of the library; until then flate2's | Ordinary gzip, 3 KB smaller; it takes 0.2 s, and nobody waits for it |
| ffmpeg | At the lowest priority (`process.rs`) | The game goes first |
