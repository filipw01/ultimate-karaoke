# Porting yt-dlp's updates and the thumbnails to `uk-youtube`

> **Status:** Current · **Last updated:** 2026-12-17

From `da8a41b`; the files are the same at `ff2053f`. The rules of the port are those of [`uk-core`](../uk-core/PORTING.md).

| C# | Rust (`src/`) |
|---|---|
| Infrastructure: `YtDlpUpdater.cs` | `updater.rs` |
| App: `Services/YtDlpService.cs` | `yt_dlp.rs`; `ShowError` is `errors.rs` |
| App: `Services/ThumbnailService.cs` | `thumbnails.rs` |
| Core: `Sidecars/YtDlpVersion.cs` | `uk-core`, `yt_dlp_version.rs`, with its tests |
| App: `Services/SongImages.cs` | Not here: the app goes through `uk-core`'s `SongPicture::candidates` and asks `Thumbnails` for the YouTube ones |

DJ has no tests for these services. All here are new and ask a server on this computer, never GitHub or YouTube.

## How the app uses it

```rust
let updater = YtDlpUpdater::new(paths.sidecars())?;
let yt_dlp = Arc::new(YtDlp::new(updater, sidecars.yt_dlp(), |news| { /* to the page */ }));
let asked = yt_dlp.clone();
let resolver = YouTubeResolver::new(move || uk_media::YtDlp { path: asked.program(), js_runtime: … });
yt_dlp.start(is_online).await; // in the background, when the window is there
```

The settings page shows `status()` and has one button: `update()` when `update_available`, else `check()`. When a song
fails, `YouTubeErrors::show` says whether that is a dialog or a toast, and with which words.

## Different on purpose

| What | C# | Here | Why |
|---|---|---|---|
| An update fails at its last step | yt-dlp is gone until the next update or start | The version before is put back | – |
| An update fails before | The half unpacked copy stays until the next update | It is deleted | 100 MB |
| Two updates, or an update during a check | Both run; only the button is off | The second does nothing | Both would write the same folder |
| The program is still held by another one at its first start ("text file busy") | The update fails | It tries again | Linux: any program the app starts at that moment holds the file for an instant |
| `yt-dlp --version` hangs | Waits for ever | Given up after a minute | – |
| Time limit of the download | None once it began | None as a whole, but a minute without a byte ends it | A lost Wi-Fi would leave "Updating…" for good |
| Age of the version | Local date | UTC | One day more or less does not matter |
| Thumbnail of something that is no video id | Asked for, and a file name made from it | `None` | A song's `#YOUTUBE` may hold anything, also `../` |
| A thumbnail half written | Would be kept | Cannot be seen: written under another name first | – |

Kept from DJ, and worth knowing: the updated copy always wins over the one the app brings, also when a newer app brings a
newer one. The check at start then offers the update.

**The JavaScript runtime for yt-dlp is quickjs-ng, shipped as `qjs` next to yt-dlp** (decision D10 in the
[plan](../../docs/plan.md)). `SidecarLocator::js_runtime` in `uk-store` looks for that name, in the app's own folder only. One
real lookup on Linux with yt-dlp 2026.12.06 and quickjs-ng 0.18.0 gave the same formats as Node, about 2.5 s slower. The
published files are called `qjs-linux-x86_64` and the like: packaging has to rename them.

## Open

- The zip files GitHub publishes were not tried, because tests must not ask GitHub. The names and the layout are DJ's. One
  real update on each system has to be done by hand.
