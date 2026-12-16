# Shared chart fixtures

> **Status:** Current · **Last updated:** 2026-12-16

The app reads UltraStar charts in three places, so each chart here has its expected result next to it, for all three
test suites ([plan, risk R10](../../docs/plan.md#10-risks)):

| Name in the files | Parser | Test |
|---|---|---|
| `typescript` | `packages/chart` (`parseUltrastar`, `chartHeaders`, `singerNames`, `songStatus`) | `packages/chart/test/fixtures.test.ts` |
| `python` | `creator/backend/services/`: `reference_comparison.py` (`parse_ultrastar_file`), `song_library.py`, `ultrastar.py`, `duet.py`, `song_tags.py` | `python3 -B fixtures/charts/check_python.py` |
| `dj` | Ultrastar DJ's `UltraStarParser.cs`, being ported to `crates/uk-core` | none yet: for the port to add |

All lyrics, titles and names are invented. The charts test reading only; they are not playable songs.

## The files

`<name>.txt` is the chart. Its exact bytes matter: `.gitattributes` keeps git from converting line endings, and an
editor must not "fix" the encoding. `<name>.expected.json` is UTF-8:

```jsonc
{
  "about": "What this chart is for.",
  "headers": { "BPM": "300,5" },      // as written, trimmed, keys upper-case
  "read": {                            // what the headers mean; a field that isn't there has no value
    "title": "", "artist": "", "bpm": 300.5, "gapMs": 1250.5,
    "audioFile": "", "vocalsFile": "", "instrumentalFile": "", "coverFile": "", "backgroundFile": "",
    "videoFile": "", "youtubeId": "", "videoGapSec": -1.25, "startSec": 2.5, "endMs": 90000,
    "year": 2026, "language": "", "genre": "", "edition": "", "creator": "", "comment": "",
    "tags": [], "draft": true,         // #TAGS without the reserved entry Draft; none: [] and false
    "relative": true,                  // #RELATIVE:yes
    "singers": { "p1": "Anna", "p2": "Ben" }
  },
  "midiShift": 60,                     // what the engine adds to every pitch on import (below)
  "tracks": [                          // one with singer null, or one each for singers 1 and 2
    { "singer": null, "elements": [
      { "type": "normal", "startBeat": 0, "duration": 4, "pitch": 0, "syllable": "Hel" },
      { "type": "break", "startBeat": 14, "endBeat": 16 }   // endBeat only where the file has a second number
    ] }
  ],
  "merged": [],                        // duets only: the editor's one list, shared elements once with singer "both"
  "differs": { "dj": { "read.bpm": null } }                 // below
}
```

- **Types**: `normal`, `golden`, `rap`, `rapGolden`, `freestyle`, `break`.
- **Pitches** are the file's numbers. `midiShift` is 60 for charts relative to C4 = 0 (median pitch below 30), which the
  engine moves to MIDI numbers when it imports them (`to_midi_pitches`), else 0.
- **Syllables** keep their spaces: they say where words end.
- **Lines**: Ultrastar DJ groups the notes of a track into lines. An element list gives the same: a line starts after
  each `break`, and its start beat is the break's `startBeat` (0 for the first line).

### `differs`

The main part is the reading we would want. Where a parser is known to read something else, `differs.<parser>` says
what: each key is a path in the JSON, its value replaces the one there, and `null` means the field has no value.
`"readable": false` means the parser doesn't see a song at all. A test takes the expectation, applies its own parser's
entries and compares. **When a difference is fixed in a parser, delete its entry here.**

## Known differences

| Chart | What | `typescript` | `python` | `dj` |
|---|---|---|---|---|
| `type-with-colon` | `F: 4 4 0 free` | rap (the Creator Tool's legacy rap) | rap | **freestyle** (found in a real chart) |
| `type-with-colon` | `G: 12 4 0 shout` | note lost | note lost | golden rap |
| `no-space-after-type` | `:0 4 0 la` | note lost | note lost | read |
| `tabs` | A tab before the syllable | note lost | read | read |
| `empty-syllable` | `: 4 4 0` (ends after the pitch) | note lost | read | read |
| `after-end` | Lines after `E` | **read as notes** | ignored | ignored |
| `line-break-dashes` | `---` | a line break at beat 0 | ignored | a line break at the beat of the one before |
| `duet-p3` | A `P3` track | sung by both | sung by both | not known: its notes stay with the singer before it |
| `duet-name-conflict` | `#P1` and `#DUETSINGERP1` differ | `#P1` | `#P1` | the last one in the file |
| `mp3-and-audio` | `#AUDIO` and `#MP3` differ | not read | `#AUDIO` | the last one in the file |
| `blank-line-in-headers` | Headers after a blank line | read | read | ignored, so BPM becomes 120 and GAP 0 |
| `video-youtube-link` | `#VIDEO:https://…` (also a bare id) | not read | taken as a **file name**, no link | the YouTube id |
| `video-usdb-audio-key` | `#VIDEO:a=<id>` | not read | ignored (only `v=`) | the YouTube id |
| `tags-untidy` | Repeated tags, double spaces | once, single spaces | once, single spaces | as written (the filters list each once) |
| `encoding-cp1252` | Windows-1252 | gets decoded text | read | every special letter becomes `�` |
| `encoding-utf16le-no-bom` | UTF-16 without a mark | gets decoded text | read | no song |
| `line-endings-cr` | CR only | read | read (`main.py` converts it first) | no song |

Differences that every chart shows, so they have no `differs` entry:

- **Python drops the spaces around a syllable** (`parse_ultrastar_file`); `check_python.py` trims before comparing. It
  also returns notes and breaks as two lists. The chart text the editor gets keeps the spaces.
- **Ultrastar DJ** keeps only the first number of a line break: ignore `endBeat`. It also drops a break that leaves an
  empty line. It keeps `#TAGS` as text (`Song.Tags`, `Song.IsDraft`): compare its entries without `Draft`.
- **A duet without names**: TypeScript and Python say "Singer 1" and "Singer 2", Ultrastar DJ says nothing.
- **What is read at all**: `packages/chart` gives `headers`, `singers`, `tags`, `draft`, `tracks` and `merged`, from
  text (it doesn't decode files, and reads no numbers from headers). Python reads no `startSec`, `endMs` or `relative`
  here. `merged` doesn't apply to Ultrastar DJ.
- **GAP** with a fraction is read by all, but the engine's import keeps whole milliseconds (1250.5 becomes 1250).

Seen in the code, without a chart here: Python stops at any line that starts with `E`, the others only at `E` itself
(or not at all); Ultrastar DJ and Python accept a negative note length, TypeScript doesn't; a header with a space in its
name (`#TITLE :x`) is read by Ultrastar DJ and the Python song library, not by the other two readers.

## How the expectations were checked

They were written by hand from the format's rules, then compared with the parsers. `typescript` and `python` run against
them. `dj` was compared with a temporary line-by-line transcription of `UltraStarParser.cs` (there is no .NET on this
machine); the Rust port's test is the real check.
