# USDB lookup

> **Status:** Current · **Last updated:** 2026-12-09

The first time a processed song opens in the editor, the app searches [USDB](https://usdb.animux.de) (the UltraStar
song database) for the same artist and title. When USDB has the song, a bar above the editor offers its chart:
**Use this chart** replaces the generated chart; **Keep generated** dismisses the offer.

## Account

USDB only lists and serves charts to logged-in users. Sign in under **Settings → USDB account**; the app checks the
login with USDB before storing it in `usdb-account.json` in the app's data folder, readable only by the user (the
password is stored as plain text there). Without an account, nothing is looked up.

## When the app looks a song up

- Once per song: after USDB has answered (with or without charts), the session is marked `usdb_checked`. A lookup
  that fails (offline, USDB down) is tried again the next time the editor opens.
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
