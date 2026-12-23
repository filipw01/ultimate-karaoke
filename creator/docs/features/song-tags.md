# Song tags and drafts

> **Status:** Current · **Last updated:** 2026-12-09

A song can have **tags** such as Christmas or Party, and a **status**: a chart the app generated is a **draft**
(singable, but possibly inaccurate) until the user marks it **done**. Both are saved in the song file's `#TAGS`
header, so they travel with the song into the Songs folder and into a karaoke game that reads `#TAGS`.

## In the app

- **Editor toolbar**, next to **Song files**: a **Draft** badge with **Mark as done**, or **✓ Done** with
  **Mark as draft**; and **Tags** (or **Add tags**), which opens the tag editor. Tags are added by typing (Enter or a
  comma) or from the suggestions: the tags of the user's projects and song library, then the format's common ones
  (Party, Christmas, Halloween, …). Changes are saved at once and update the song folder. They aren't part of the
  editor's undo history: toggle again to go back.
- **Text editor**: shows the `#TAGS` line; changing it there saves the tags and status the same way.
- **Home**: recent projects show a **Draft** badge and their tags; processing queue rows show **Draft** and
  "In your songs folder as a draft"; the song library has a **Tags** column and a filter (**All songs**,
  **Drafts**, or one tag), and its search finds tags and "draft".

## How they are stored

One header, the UltraStar format's keyword list (format 1.1.0, comma-separated, "any reasonable keyword for this
song"):

```
#TAGS:Draft, Christmas, Party
```

- `Draft`, in any case, is the status; every other entry is a tag. The spec reserves no tags: `Draft` is this app's
  convention, and a game that shows tags shows it as one, which reads right.
- Written `Draft` first, separated by `, `. Entries are trimmed and kept once, ignoring case (the first spelling
  stays); a tag can't contain a comma. A header that already says the same isn't rewritten.
- The chart is the only place they are kept: there is no session field to get out of step with the file, so an
  import or a song-library chart brings its tags and status along, and `list_charts` reads them for the library.
- `#TAGS` is a newer header than the legacy style the app writes (`#MP3`, no `#VERSION`), as in USDB's own charts. A
  reader that doesn't know it ignores it.

`services/song_tags.py` reads and writes the header (`song_tags`, `with_tags`, `carry_tags`);
`packages/chart/src/songTags.ts` is its twin for the editor and the lists.

## Writing them

`POST /api/song-tags/{session_id}` with `{"tags": [...]}` and/or `{"draft": true|false}` (what's left out stays)
rewrites `#TAGS` in the session's chart and its stored `.txt` files, then schedules the song-folder autosave. It
answers `{"tags": [...], "draft": bool}`.

The editor doesn't own `#TAGS`: it reads it apart from its extra headers, never sends it back, and
`/api/save-editor` ignores a `#TAGS` an editor sends and keeps the stored one. So an editor that loaded the chart
before the user marked it done can't make it a draft again.

## When they change

Tags describe the song, so they are carried over whenever its chart is replaced. The status changes only when the
user sets it, when the app generates a chart, or when USDB's chart is used.

| What happens | Tags | Status |
|---|---|---|
| Generating a chart (Step 3, the processing queue), a lyrics-only or an empty chart | kept from the chart it replaces | draft |
| **Mark as done** / **Mark as draft**, the tag editor, `#TAGS` in the text editor | as set | as set |
| An editor save, restoring a backup | kept | kept |
| Using USDB's chart instead ([USDB lookup](usdb-lookup.md)) | kept, the chart's own added | not a draft: a published chart |
| Importing a chart, opening one from the song library | the file's | the file's |
| Projects from before this feature | none | done: they have no `Draft` tag and aren't rewritten |

The chart replaced by USDB's is kept in **Backups** as it was, a draft. Restoring it keeps the song's current
status: mark it as a draft again if needed.

## The processing queue

When a queued song's chart is generated, the queue schedules the song-folder autosave
(`ProcessingQueue(publish=song_autosave.schedule)`). With a Songs folder set, the song gets its `Artist - Title/`
folder at once, game-ready and marked as a draft, without being opened. Without a Songs folder nothing is written;
choosing one later writes the songs the queue has made. If writing fails, the song's row in the queue says why.

- The autosave also prepares the music video in the background, as it does for an opened song: the song's YouTube
  link, otherwise a YouTube search for the official video (turned off per song in **Song files**). The queue goes on
  with the next song meanwhile.
- A folder of the same name that is already there (the song from elsewhere) is left alone: the draft gets
  `Artist - Title (2)/`, as an opened song would.
- USDB is still looked up when the song is first opened in the editor. Using USDB's chart then replaces the draft in
  the Songs folder; the folder and file names stay.
- A song whose chart was finished but not yet written when the app closed is written when it is opened, or when the
  Songs folder setting is saved.

## Exports

- Game files (the Songs folder, the ZIP, the single `.txt`, export to a folder) keep `#TAGS` as it is, `Draft`
  included: the game can tell a draft.
- The USDB `.txt` (`format_for_usdb`) keeps the user's tags and leaves `Draft` out: it is a local status, not
  something to publish.

## Alternatives considered

- **`#GENRE`** (`#GENRE:Pop, Christmas, Draft`): every game with a genre filter would show it.
  Rejected: keywords and a status aren't genres, and other games and USDB show them as genres (the USDB upload would
  publish "Draft" as one). A real genre such as "Pop, Christmas" can still be typed as `#GENRE` in the editor's text
  view; the save keeps it (`services/song_metadata.py`).
- **A title suffix** (`Song [DRAFT]`): every game would show it with no change. Rejected: the title is the song's
  identity, used for the song folder and file names, the USDB lookup, "already in your songs" and sorting. The app
  writes `#TITLE` from the session, and marking a song done would rename its folder and files.
- **`#COMMENT:Draft`**: rejected: free text with no defined meaning ("no
  definition for what this attribute should be used"), often already used ("made with …"), single-valued, and no
  game filters by it.
- **A custom header** (`#STATUS:Draft`): rejected. It isn't in the format, no game reads it, and the game-ready file
  drops unknown headers (`format_for_download`).
- **A session field** like the genre: rejected. It's a second copy that can get out of step with the file, an import
  loses it unless read back, and existing projects would need a migration.
