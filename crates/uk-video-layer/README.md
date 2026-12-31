# uk-video-layer

The song's video below the window's transparent web view. The app has one window, with a picture for the game (the whole
window while a song is sung, the box of the Game Player card otherwise) and one for the preview or the editor. The page leaves a hole and says where it is; the picture shows
through. The web view keeps mouse and keyboard, and nothing of it is repainted for a new frame. Why it is built this way:
[spike S1](../../spikes/s1-video-layer/RESULT.md).

## How the app calls it

On the main thread, once:

```rust
// The window is made with `transparent: true`.
let setting = settings.video_layer.parse().ok();              // "subsurface", "cairo", "gl"; anything else: automatic
let layer = VideoLayer::attach(&gtk_window, web_view.upcast_ref(), setting)?;
let picture = layer.picture();                                 // one for each hole of the page
let sink = picture.sink();                                     // Send + Sync, for the player's thread
```

In Tauri, `window.gtk_window()` gives the first and, inside `window.with_webview(|view| …)`, `view.inner()` the second.

| Call | When |
|---|---|
| `sink.show(frame)` | for every frame, from any thread; returns at once |
| `sink.clear()` | another song, or none: black instead of the old picture |
| `picture.set_rect(Some(rect))` | the page moved its hole: CSS pixels inside the web view |
| `picture.set_rect(None)` | the page shows something else; the last picture comes back with the next rectangle |
| drop `picture`, `layer` | the window closes. A sink that is still somewhere does nothing from then on |

What the page has to do:

- Be transparent in the hole only, and paint the rest. Below it everything is black.
- Send the rectangle from a `ResizeObserver`, rounded by its edges (not left and width on their own), or a line of black
  shows at one side.

The picture keeps its proportions and is as large as it can be in the hole; the rest of it is black. Where two holes
overlap, the picture made later lies above.

How `uk-media`'s frames get here: the wrapper in [its README](../uk-media/README.md#the-picture-with-uk-video-layer).

## Which layer

| Layer | Where | How |
|---|---|---|
| `subsurface` | Wayland, chosen there | Surfaces below the window's own: a black one and one for each picture. The compositor reads the frames where they are and scales them |
| `cairo` | X11, chosen there | A widget below the web view, drawn by the processor |
| `gl` | If Wayland lacks something `subsurface` needs, or by setting | The same widget, drawn by OpenGL |

A setting that cannot work here is replaced, and the log says so. `layer.kind()` tells what it became.

`picture.stats()`: on Wayland `shown` is what the compositor reports as on the screen; for the widgets it is what was drawn.

## macOS

The Apple Silicon build places a black AppKit view below the transparent WKWebView. Each picture has a
Core Animation layer. The decoder queues at most one main-thread callback per picture, replacing stale frames.
Core Graphics copies the newest BGRX frame so the player can reuse its memory. The layer counts submissions,
not display refreshes. Run the synthetic view test described in [tools](../../tools/README.md).

## Windows and the original porting plan

On Windows `VideoLayer::attach` returns an error, so the app runs without a picture. The interface is the same except for what
`attach` takes (the window's `HWND`, the `WKWebView`). What belongs behind it, with the sources and risks:
[WINDOWS-MACOS.md](../../spikes/s1-video-layer/WINDOWS-MACOS.md).

With the one window (the plan's D18) there is less to do and to find out than S1 expected:

- Gone: one picture in several windows (an assumption on both systems), windows placed on a certain screen, fullscreen on
  two screens at once (macOS Spaces), a screen that is unplugged under a singers' window, and all the app's own code for
  these, which never ran there.
- Left: the layer itself, about 300 lines for each system, with two pictures in one window; whether the web view's
  transparency holds in the installed versions, over hours and after sleep; the power use on macOS.

### Original experiments and remaining acceptance checks

In this order; each step decides whether the next is worth doing. Use an ordinary machine (a laptop from about 2020).
On 2026-12-17, before the display windows went, all our crates and the app passed `cargo check` for
`x86_64-pc-windows-msvc` and `aarch64-apple-darwin` on Linux, with stand-ins for the C compilers: the types fit, nothing was
linked or run.

**1. The app as it is.**

| | Windows 10 or 11 | macOS 14 or later |
|---|---|---|
| Needs | Rust 1.100, Node 26, Visual Studio Build Tools (C++ and the Windows SDK), the WebView2 runtime | Rust 1.100, Node 26, Xcode's command line tools |
| Libraries | `libmpv-2.dll`; `portaudio.dll` beside the program | `libmpv.2.dylib`, `libportaudio.2.dylib` (Homebrew's `mpv`, `portaudio`) |

```sh
cd apps/desktop && npm install && npm run build
cargo run --release --manifest-path src-tauri/Cargo.toml -- --data-dir <new folder> --songs <folder> --library-dir <folder of libmpv>
```

Play a local song with a video. Expected: the game fills the window with sound, lyrics and notes, black where the video
belongs, the scores, and 14 s later the app's page again; in the log `no video layer: not written for windows yet` (or
`macos`). If this fails, repair it first: it says nothing about the video.

**2. One colour under the web view.** A day's work at most. A Tauri window with `transparent: true` and a page that is
see-through in one rectangle and has a button over it:

- Windows: `IDCompositionDevice::CreateTargetForHwnd(hwnd, FALSE)`, a visual with a `CreateSwapChainForComposition` swap
  chain, filled with magenta. Also with `no_redirection_bitmap(true)`.
- macOS: a layer-hosting `NSView`, added with `addSubview:positioned:NSWindowBelow relativeTo:` the WKWebView, with a
  magenta `IOSurface` as its layer's `contents`. Also as a signed `.app`, not only from the terminal.

Look at it with your eyes or a screenshot, not at counters. **The magenta shows in the rectangle only and the button takes
clicks: step 3.** It does not show: step 4.

**3. Moving pictures.** Write `src/windows/` or `src/macos/` behind this crate's interface, about 300 lines as in
`src/linux/subsurface.rs`, and the window for the new system in `examples/window.rs`, which is for GTK now. Run the test
picture at 60 a second, 1280×720, in a window that fills a screen of 1920×1080, with `--two`, for ten minutes. Then step 1's
song, and the preview while the card shows the song's last picture.

**4. Only if 2 or 3 fails: the next native way, then pictures in the page.** Windows: a child window below the web view.
macOS: a `CAMetalLayer`. Then the `page` layer of [the spike](../../spikes/s1-video-layer/ui/view.js) (`pageVideo`, with
the `frame://` address from its `main.rs`), under the game canvas, with a video of 30 pictures a second. The rest of the
spike's program is for Linux.

### What the result means

| | Go: the native layer | Fallback: pictures in the page | No-go for that system |
|---|---|---|---|
| Comes from | Step 3, or the other native way in step 4 | Step 4 | Step 4 |
| Pictures on the screen | 99 of 100 at 60 a second | 95 of 100 at 30 a second | fewer |
| Game canvas over it | 60 frames a second, under 1 % of them later than 25 ms | at least 50 a second, and the lyrics' fill looks even | below that, or it stutters visibly |
| Clicks | all reach the page | the same | – |
| Resizing, fullscreen | black may show beside the picture for a moment, the desktop for at most two frames | the same | – |
| Sleep and wake, the window on another screen and back, three hours open | the picture comes back by itself | the same | it stays black or white until a restart |
| Then | finish the layer, ship | ship with it, with 720p30 as the most; note the processor load (twice the native one on Linux) | no video there. The plan's gate (S1 without a fallback) then asks for plan B on that system |

The 60 frames and the 720p are the plan's; the other limits are a proposal from what Linux reached. Two findings are no
reason to stop: a picture that trails the edge while a window is resized (it does on Linux too), and higher power use on
macOS, which has to be measured with `powermetrics` and told to the owner.

**Windows alone, once it works:** WebView2 updates itself, and some of its versions were reported to have lost their
transparency. Run step 2's window with the Stable and the Beta runtime. If one of them is opaque, the app needs a fixed
runtime of its own before it ships; the layer itself is still a go.

## Checking it

`examples/window.rs` shows a moving test picture under a plain GTK window with a WebKit view, without sound, and closes
by itself: `cargo run --release -p uk-video-layer --example window -- --steps --seconds 10`. `cargo test` covers only
the setting's names; the rest needs a window system.

Measured on 2026-12-17 in invisible sessions, 60 frames a second, when the app still had windows of its own for the
singers: three full-screen windows of 1920×1080 at once, more than the one window asks for. "Shown" is the worst window;
the 4 to 11 missing frames are mostly from the start, before the page has said where its hole is.

| Session | `subsurface` | `gl` | `cairo` |
|---|--:|--:|--:|
| KWin, Wayland | 533 of 540 | 535 of 540 | 533 of 541 |
| KWin, X11 | – | 529 of 541 | 535 of 540 |
| GNOME (Ubuntu 26.04), Wayland | 954 of 960 | 956 of 960 | 535 of 541 |
| GNOME, X11 | – | not measured cleanly | 835 of 840 |

Two pictures in each of these windows (`--two`), `subsurface`: 472 of 480 shown in the worst one.

A click on a button over the video arrived in every window where clicks were tried (all but GNOME with `gl` and with
`cairo` under Wayland). Scale 1.5, resizing, hiding and showing the window, taking the video away and dropping the layer
work; no frame stays held at the end. While a window is resized, video and hole can be apart for a frame; black shows
then, never the desktop.

Under GNOME with X11 a window that opens while the activities overview is shown may stay black until it is repainted.
The same happens without this layer.
