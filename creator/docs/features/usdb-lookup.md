# USDB lookup

> **Status:** Current · **Last updated:** 2027-01-01

A new song in the queue takes its chart from [USDB](https://usdb.animux.de) (the UltraStar song database) when there is
one that fits the recording; only otherwise are notes made for it.

## In the queue

The `lyrics` step has the source `usdb` by default (`main.py` `_usdb_for_queue`): after the separation it looks the song
up and tries up to three of the charts found, best first. Duets are left for the editor to offer. The first one that
fits becomes the song's chart, and tempo, pitch, align, notes and write are `skipped`.

**Does it fit?** (`services/chart_fit.py`) USDB's timing follows the audio its author used. So a line or two are
aligned to the vocals in three places: the first words, some in the middle and some near the end. Only the 30 s around
each go through the aligner.

- The first words are looked for 8 s around the chart's time, then 60 s (a video with an intro).
- A place counts when at least 60 % of its syllables are heard in the chart's rhythm, within 0.2 s. One that can't be
  heard is tried again some lines on, twice.
- All places must ask for the same shift, within 0.25 s. Then GAP (and `#START`, `#END`, `#PREVIEWSTART`) move by it; less
  than 0.06 s is left alone. Another edit, tempo or language doesn't pass.

**When it isn't used:** no account, USDB out of reach, no chart that fits, a song that has a chart already (making it
again is for notes of one's own), or settings chosen for pitch, alignment or notes. Naming the source (`"lyrics":
{"source": "usdb"}`) asks for it in these last two cases too; `"lrclib"` never asks USDB. A failed look-up costs the song
nothing but the time.

The chart's words stay as the song's lyrics, so a retry from `align` makes notes for them. USDB's chart isn't a draft, so
replacing it needs `replace_done`. The row of the `lyrics` step has `usdb`: `{id, shift_ms}`.

## In the editor

The first time a processed song without USDB's chart opens in the editor, the app searches [USDB](https://usdb.animux.de) for the same artist and title. When USDB has the song, a bar above the editor offers its chart:
**Use this chart** replaces the generated chart; **Keep generated** dismisses the offer.

## Account

USDB only lists and serves charts to logged-in users. Sign in under **Settings → USDB account**; the app checks the
login with USDB before storing it in `usdb-account.json` in the app's data folder, readable only by the user (the
password is stored as plain text there). Without an account, nothing is looked up.

The desktop app lends the engine its own USDB login when the engine starts or the user signs in, unless the engine has
one or the user signed out there (`signed_out`).

## When the app looks a song up

- Once per song: after USDB has answered (with or without charts), the session is marked `usdb_checked`. A lookup
  that fails (offline, USDB down) is tried again the next time the editor opens.
- Not for songs whose chart the queue took from USDB, or for which it found none. Charts it found to be of another
  recording are offered with that remark (`unfit`).
- Not for imported charts or charts opened from the song library: they already are charts.

## Matching

`services/usdb.py` searches USDB's song list by the main artist (without "feat." guests) and the title without
version noise ("(Remastered)", "- Live"), then by the title alone if that finds nothing. A listed song matches when
its title is the same and its artist about the same (the bar lyrics search uses). Up to five matches are offered, best
first: non-duets before duets (duets first for a duet), closest artist and title, then the most viewed.

## Replacing the chart

`POST /api/usdb/apply/{session_id}` downloads the chart and loads it the way an import does (relative pitches to MIDI
numbers, duet names to `#P1`/`#P2`), with the session's own artist and title. It then:

- keeps the replaced chart as a backup (**Backups** restores it);
- takes the chart's creator, genre, year and edition when the song has none, and its YouTube link when it has none;
- keeps the song's tags, adds the chart's own, and ends the draft status: USDB's chart isn't one the app generated
  ([Song tags and drafts](song-tags.md));
- clears the cached pitch lines and the editor's undo history, which were on the old chart's beat grid.

USDB's timing follows the audio its creator used. When this song's audio starts differently, adjust the GAP.

A song from the processing queue is already in the Songs folder, as a draft, before it is opened; using USDB's chart
replaces it there.
