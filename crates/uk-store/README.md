# uk-store

> **Status:** Current · **Last updated:** 2026-12-24

What the app keeps on disk: the library's database, the song folders and what changes in them, history, ratings, the stored
USDB catalog, settings and their backup, and where the programs it needs lie. No network.

Run: `cargo test` and `cargo clippy --all-targets` in `crates/`. `real_library_tests` scans `$ULTRASTAR_SONGS` into a
temporary database, prints times (`--nocapture`), and is skipped without it.

## Decisions

| What | How | Why |
|---|---|---|
| The database's version | `database.rs` lists what each version added. Older ones are upgraded; where a column needs the charts, they are scanned once more | A library is never thrown away for an update |
| A song made here | `songs.creator_session` has the project's id from the hidden file in the song folder. Two names of that file are read, one is written (`CREATOR_SESSION_FILES`) | Opening a song for editing, also one made by an earlier version |
| A file whose name differs from the chart's only in case (`Song.MP3`, `Song.mp3`) | Found if it is the only one beside the chart; with two, none. The library has the name on disk; the chart is not touched | Charts made on Windows. The engine does the same when it opens a song |
| Connections | One, shared by the stores (`Database`) | One file, little to configure |
| A damaged `library.db` | Put aside as `library.db.damaged`, a new one begun | The songs can be scanned again, and the app starts |
| Scanning a folder that is not there | `ScanError::FolderMissing`; the songs stay | An unplugged drive is not an empty one |
| An empty folder of which songs are known | Counts as not connected until somebody rescans it | The mount point of a drive that is not plugged in |
| A source without any songs | Scanned at each start | A new library after a damaged one |
| Switching a source on | Its songs as they were, then a rescan in the background | Nobody watched it while it was off |
| A rescan that finds nothing new | Writes nothing and tells nobody | Background rescans should not make the interface redraw |
| Columns Ratings, Liked, Accuracy | Shown; a document that never had one of them gets them once (`ratingColumnsShown`) | Nobody found them (owner, 2026-12-22) |
| Messages ("Drive removed: …") | `LibraryEvent`; the app has the texts | No interface in here |
| Staging a backup that breaks off | Only complete ones are applied at the next start | Half a backup is worse than none |
| A backup's list of contents | Two names are read, one is written (`MANIFEST_NAMES`) | Backups of earlier versions can be restored |
| Settings files | Readable by the user only | `usdb.json` holds a password (the engine protects its own the same way) |
| The old difficulty for everybody | `PlayersDocument::load` gives it to the players who have none | Each player has their own (D13) |

## How the library follows the folders

One thread per `Library` and one watcher (`notify`) per source that is on and there.

- A watcher tells only about charts, the files with a project's id, folders and new files: a chart beside a new file is read
  again if it misses one. Other hidden files and folders do not count: the engine builds an export in a hidden folder and
  renames it.
- Events are collected until 300 ms pass without one, at most 2 s. Then each path is compared with the disk: what is
  there is read, what is not there is removed with everything below it. The events themselves are not trusted, so their
  order and number do not matter.
- If the system lost events, the source is rescanned.
- Every 5 s the folders are checked. A folder that is gone keeps its songs (greyed); when it is back it is watched first,
  then rescanned.
- Updates and scans wait for each other.

Changes made while the app is closed are not noticed at the start: the app can call `rescan`.
