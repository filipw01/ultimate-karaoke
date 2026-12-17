# Saving a library song into its own file

A song opened from the song library (`/api/song-library/open`; its session has `library_chart`) is saved into the file it
came from. That file is the user's, so a save starts from the file as it is on the disk and replaces only what the app has
otherwise (`services/library_chart.py`, called by `services/song_autosave.py`). Songs the app made itself are still
written as a whole (`write_chart`).

## What is replaced

| In the file | Replaced when |
|---|---|
| `#TITLE`, `#BPM`, `#LANGUAGE`, … | the app's value *means* something else than the file's. `#BPM:110,965` and the app's 110.97 mean the same, as do `Polish, German, Russian` and the two languages a project can have |
| Tags the app doesn't know (`#FIXER`, `#RESOLUTION`) | the user changed or removed them in the editor's text view (`library_removed_tags` in the session) |
| `#MP3`, `#AUDIO`, `#VOCALS`, `#COVER`, … | the project has another file than the one it was opened with, or the user removed it. A tag whose file is missing or unreadable stays |
| `#VIDEO`, `#VIDEOGAP` | the user chose a video, left it out, or changed the gap |
| A duet's medley | never: the editor doesn't show it. A chart generated again at another tempo loses it, its beats would be wrong |
| Note lines | the note isn't the same (beats, pitch, words, kind). Unchanged notes keep their line, with the spaces and apostrophes it has |

Anything else stays where it is: lines the app doesn't know (`B 234 130`), text below the `E`, the encoding, the line
ends, and whether pitches count from C4 or are MIDI numbers. When a new word has letters the encoding lacks, the file
becomes UTF-8. The editor's own tags (a metronome) don't get into the file.

**`#RELATIVE:yes`.** In such a chart the beats begin again at every line. They are counted from the start of the song when
the chart is opened (`to_absolute_beats`), and written that way, without the tag.

**Videos.** For a library song the app never looks for a video by itself. It does when the user asks (`retry_video`) or
gives a link (`video_url`), and then keeps its own video up to date.

## The way back

Before the app writes over a version of the file that it didn't write itself, it copies that version to
`library-originals/` in the data folder: once at the first save, and again whenever somebody changed the file in between.
`index.jsonl` says where each copy was. If the copy can't be made, nothing is written and the song shows the error. The
copies stay when the project is deleted; nothing removes them.

**Restoring.** `GET /api/song-library/originals?folder=…&chart=…` lists the kept versions, newest first (the last one is
the file as the app first found it): `{originals: [{copy, time, bytes, current}], session_id}`. `POST
/api/song-library/originals/restore` with `{folder, chart, copy}` puts one back, byte for byte. The file as it is now is
kept as another version first, so restoring can be undone the same way. If the song has a project, the project is read
again from the restored file: notes, names, pictures, video. Its previous chart is in **Backups**, and stems that were
separated stay (the next edit saves them with the song again). 409 while the song is being processed, 404 for a version
that isn't there. An open editor must load the chart again afterwards. Versions are found by the chart's path: after the
song's folder is renamed or moved they are still in `library-originals/`, but not in the list.

A project keeps the notes it was opened with: what somebody changed in the file's notes afterwards is replaced by the
project's at the next save (and kept as a copy). Other tags added by hand stay.
