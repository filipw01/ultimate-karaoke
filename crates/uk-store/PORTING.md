# Porting `UltrastarDJ.Infrastructure` to `uk-store`

> **Status:** Current · **Last updated:** 2026-12-16

The storage side of Ultrastar DJ: `src/UltrastarDJ.Infrastructure` (folders `Library`, `Settings`, the stored catalog of
`Usdb`, `AppPaths`, `SidecarLocator`) and `LibraryService` of the app. Not here: USDB itself, the songbook server and its
tunnel, updating yt-dlp (network). The rules of the port are those of [`uk-core`](../uk-core/PORTING.md).

Run: `cargo test` and `cargo clippy --all-targets` in `crates/`. `real_library_tests` scans `$ULTRASTAR_SONGS` into a
temporary database, prints times (`--nocapture`), and is skipped without it.

## Files

| C# | Rust (`src/`) |
|---|---|
| `AppPaths.cs` | `app_paths.rs`; the folder is `UltimateKaraoke` |
| `Library/SqliteSongRepository.cs` | `database.rs` (schema, upgrades), `song_repository.rs` |
| `Library/SqliteLoadFailureStore.cs` | `load_failure_store.rs` |
| `Usdb/SqliteUsdbCatalog.cs` | `usdb_catalog.rs` |
| `Library/LocalFolderScanner.cs` | `folder_scanner.rs` |
| `Library/FileSystemExistence.cs`, `SongNotesLoader.cs` | `chart_file.rs` |
| `Settings/JsonSettingsStore.cs` | `settings_store.rs` |
| `Settings/SettingsBackup.cs` | `settings_backup.rs` |
| `SidecarLocator.cs` | `sidecar_locator.rs` |
| App: `Services/LibraryService.cs` | `library.rs` |
| App: the `…Document` records in `Services/*.cs`, `LibraryColumn` | `documents.rs` |
| – | `folder_watcher.rs`: what happens in the song folders, bursts folded |
| – | `dj_import.rs`: Ultrastar DJ's settings into the new app |

## Tests

| C# | Rust (`tests/store/`) | Ported | Added |
|---|---|--:|--:|
| `SettingsBackupTests.cs` (6) | `settings_backup_tests.rs` | 6 | 1 |
| `SidecarLocatorTests.cs` (3) | `sidecar_locator_tests.rs` | 3 | 1 |
| `SqliteLoadFailureStoreTests.cs` (2) | `sqlite_load_failure_store_tests.rs` | 2 | 1 |
| `SqliteSongRepositoryTests.cs` (8) | `sqlite_song_repository_tests.rs`, `folder_scanner_tests.rs` | 8 | 11 |
| `UsdbTests.cs` (the 2 about storage) | `sqlite_usdb_catalog_tests.rs` | 2 | 1 |

New, because there were none: `app_paths_tests`, `chart_file_tests`, `database_tests`, `dj_import_tests`,
`documents_tests`, `json_settings_store_tests`, `library_tests`, `real_library_tests`, `real_dj_data_tests` (a copy of a real
data folder, when there is one), and the unit tests in
`folder_watcher.rs`.

## Different on purpose

| What | C# | Here | Why |
|---|---|---|---|
| Schema | Version 5 | 6: `songs.creator_session`, the id in the song folder's `.ultrastar-creator` file | Opening a song for editing |
| Connections | A pool | One, shared by the three stores (`Database`) | The same file, less to configure |
| A damaged `library.db` | The app does not start | Put aside as `library.db.damaged`, a new one begun | All of it can be built again |
| Scanning a folder that is not there | No songs, so a rescan empties the source | `ScanError::FolderMissing`; the songs stay | An unplugged drive is not an empty one |
| An empty folder of which songs are known | Available, and emptied by the rescan on return | Counts as not connected until the DJ rescans it | The mount point of a drive that is not plugged in |
| A source without any songs | Scanned when added only | Also at each start | Imported sources, and a new library after a damaged one |
| Changes in the folders | Found by a rescan | Followed while the app runs | Plan, 5.3 |
| Switching a source on | Its songs as they were | The same, then a rescan in the background | Nobody watched it while it was off |
| A rescan that finds nothing new | Writes all rows, raises `Changed` | Neither | Background rescans should not make the interface redraw |
| Messages ("Drive removed: …") | Sent by the service | `LibraryEvent`; the app has the texts | `uk-store` has no interface |
| Staging a backup that breaks off | Half of it is applied at the next start | Only complete ones are | – |
| Backup manifest | `"app": "Ultrastar DJ"` | `"app": "Ultimate Karaoke"` | Same file name, so each app restores the other's backups |
| Settings files | Readable as the system decides | Readable by the user only | `usdb.json` holds a password (the engine protects its own the same way) |
| Random source id | `Guid` "N" | 32 random hexadecimal digits | Looks the same |

A settings document is the same JSON. Only its spelling differs, which both apps read: letters such as "é" are written as
they are (.NET writes `é`), and whole numbers in decimal fields as `300.0`.

## How the library follows the folders

One thread per `Library` and one watcher (`notify`) per source that is on and there.

- A watcher tells only about charts, `.ultrastar-creator` files and folders. Hidden files and folders do not count: the
  engine builds an export in a hidden folder and renames it.
- Events are collected until 300 ms pass without one, at most 2 s. Then each path is compared with the disk: what is
  there is read, what is not there is removed with everything below it. The events themselves are not trusted, so their
  order and number do not matter.
- If the system lost events, the source is rescanned.
- Every 5 s the folders are checked, as in DJ. A folder that is gone keeps its songs (greyed); when it is back it is
  watched first, then rescanned.
- Updates and scans wait for each other.

Changes made while the app is closed are not noticed at the start (as in DJ): the app can call `rescan`.
