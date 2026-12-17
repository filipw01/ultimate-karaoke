# uk-video-layer

The song's video below a window's transparent web view. The page leaves a hole and says where it is; the picture shows
through. The web view keeps mouse and keyboard, and nothing of it is repainted for a new frame. Why it is built this way:
[spike S1](../../spikes/s1-video-layer/RESULT.md).

## How the app calls it

On the main thread, once for every window that shows video:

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

## Windows and macOS: not written

`VideoLayer::attach` returns an error there, so the app runs without a picture. The interface is the same except for what
`attach` takes (the window's `HWND`, the `WKWebView`). What belongs behind it, with the risks and what to test first:
[WINDOWS-MACOS.md](../../spikes/s1-video-layer/WINDOWS-MACOS.md). In short: a DirectComposition visual with one swap
chain below WebView2, and a layer-backed view with `IOSurface`s below the WKWebView.

## Checking it

`examples/windows.rs` shows a moving test picture under plain GTK windows with a WebKit view, without sound, and closes
by itself: `cargo run --release -p uk-video-layer --example windows -- --steps --seconds 10`. `cargo test` covers only
the setting's names; the rest needs a window system.

Measured on 2026-12-17 in invisible sessions, 60 frames a second, three full-screen windows of 1920×1080. "Shown" is the
worst window; the 4 to 11 missing frames are mostly from the start, before the page has said where its hole is.

| Session | `subsurface` | `gl` | `cairo` |
|---|--:|--:|--:|
| KWin, Wayland | 533 of 540 | 535 of 540 | 533 of 541 |
| KWin, X11 | – | 529 of 541 | 535 of 540 |
| GNOME (Ubuntu 26.04), Wayland | 954 of 960 | 956 of 960 | 535 of 541 |
| GNOME, X11 | – | not measured cleanly | 835 of 840 |

Two pictures in each of the three windows (`--two`), 60 frames a second, `subsurface`: 472 of 480 shown in the worst one.

A click on a button over the video arrived in every window where clicks were tried (all but GNOME with `gl` and with
`cairo` under Wayland). Scale 1.5, resizing, hiding and showing the window, taking the video away and dropping the layer
work; no frame stays held at the end. While a window is resized, video and hole can be apart for a frame; black shows
then, never the desktop.

Under GNOME with X11 a window that opens while the activities overview is shown may stay black until it is repainted.
The same happens without this layer.
