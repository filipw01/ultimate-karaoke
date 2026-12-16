# The same video layer on Windows and macOS: proposal

**Nothing here was run.** It is research from 2026-12-16 (tauri 2.13.1, wry 0.58.2, tao 0.38.0), to be proven on real
machines before the Phase 0 gate. Marks: **[doc]** vendor documentation, **[src]** source code read, **[rep]** somebody's
report or shipped project, **[inf]** our conclusion, unproven.

What stays the same on every system: libmpv's software renderer, one decode, the frame pool and `FrameBus`
(`src/frames.rs`), the page telling the core where its hole is, a dark backdrop under the video. Only the last step, "put
this BGRA picture under that web view", differs.

## Windows 10 / 11: a DirectComposition visual on the window

**Build**

- wry's normal WebView2 with `transparent: true`. No fork, no composition hosting.
- On each Tauri window: `IDCompositionDevice::CreateTargetForHwnd(hwnd, topmost = FALSE)` and a visual whose content is a
  `CreateSwapChainForComposition` swap chain.
- One D3D11 device, one 1280×720 BGRA swap chain (`ALPHA_MODE_IGNORE`), one upload and one `Present` per frame. Every
  window has its own visual; position and scale are its transform. A black visual lies below.
- `no_redirection_bitmap(true)` on the window (Tauri 2.12 and later) [src W3, T1].

**Why**

- Windows draws a window as: its own content, the non-topmost DirectComposition tree, **child windows**, the topmost tree
  [doc W1]. wry's WebView2 sits in a child window [src W2], so it lies above our tree. Alpha 0 shows what is below [doc W4].
- It has been done: Deskemy 1.2.2 (Tauri) ships this with mpv's software renderer and `bgr0` as its Windows default,
  with a start-up probe that falls back to `wid` [rep, src W5, W6].
- The layer is not a window, so clicks go to the page [inf].
- One swap chain in several visuals needs one allocation [doc W7]. Across *different windows* this is [inf]; otherwise one
  swap chain per window, each filled with `CopyResource` from one upload.

**Fallbacks, in order:** a child window below the web view (works in practice, what `wid` does; lags on moves
[rep W5, P1]); composition hosting through wry PR #1762 (unmerged, all input forwarded by hand [W9, W12]); frames in the
page (our `page` layer, measured on Linux only).

| Risk | Likelihood | Test |
|---|---|---|
| A WebView2 update breaks transparency; it updates itself. Pre-releases of 145 did [W13]; 154.0.4258.62 is reported opaque, open and unconfirmed [W14] | medium, **worst effect** | At start, put a known colour below and read the screen back; run on Stable and Beta. Way out: a bundled Fixed Version runtime |
| Desktop or an old strip visible for 1–2 frames on resize and fullscreen [rep W15] | high, cosmetic | Screen capture while toggling |
| The video trails the page's layout | high while resizing | As measured on Linux; send edges instead of a rectangle, as Deskemy does |
| A transparent window turns black after hours [rep W16, W17] | low to medium | Sleep and wake, unplug a monitor, 8-hour run |
| A second web view in the same window never shows [rep W18] | avoidable | One web view per window |
| Graphics device lost, remote desktop | low | Recreate the device |

## macOS 14+: a layer view below the WKWebView

**Build**

- `with_webview` gives the WKWebView; add an own layer-hosting `NSView` to its superview with
  `addSubview:positioned:NSWindowBelow relativeTo:`.
- A plain `CALayer` in it. Each frame is copied into one `IOSurface` of a pool of about three and set as `contents` of every
  window's layer in one `CATransaction` without implicit actions. `contentsGravity` scales, a black layer lies below.

**Why**

- wry puts the WKWebView into its own parent view as an ordinary subview [src M1]; content below it shows (wgpu, confirmed
  by a maintainer [rep M2]; Frame Player ships mpv that way [rep M3]).
- Firefox shows `IOSurface`s as layer contents [src M4]. Apple documents only images there [doc M5], and setting the *same*
  surface again does not refresh, alternating does [rep M6], hence the pool. One surface in several windows is [inf].

**Transparency** uses WebKit's private `drawsBackground` [src M1]. Since Tauri 2.12.1 the `macos-private-api` flag is not
needed for it [src T1].

**Frame rate:** `requestAnimationFrame` is capped near 60 [src M8, M9], enough for the plan's target, and stops when the
window is fully covered [src M10]. Never use it for timing (the plan's rule already).

**mpv:** `mpv_render_*` on any one thread, 64-byte aligned buffer and stride [doc X1] (the pool does both). AppKit and layers
on the main thread. `wid` is ignored by stock mpv on macOS [rep M3].

**Fallbacks, in order:** `CAMetalLayer` with one texture and one quad per window; `AVSampleBufferDisplayLayer`; a child
`NSWindow` below.

| Risk | Likelihood | Test |
|---|---|---|
| Page lags or blanks during live resize [rep M15] | high, cosmetic | Screen recording while dragging an edge |
| A transparent window costs power: about 620 against 75 mW in one measurement [rep M16] | high | `powermetrics`; opaque black window with a transparent web view in it [inf] |
| Contents do not refresh, or tear | medium | Frame-counter video in three windows, ten minutes |
| Transparent areas black or white on one version (15.7 [M17]) or only in the bundled app [M18] | low to medium | Test the signed bundle, not only `tauri dev` |
| Colours off | medium | Tag the surfaces sRGB / Rec. 709, compare a test card |
| Fullscreen Spaces | unknown | Native fullscreen on two displays |

## Existing plugins

| Project | Windows | macOS | Note |
|---|---|---|---|
| tauri-plugin-libmpv 0.3.2 [P1] | `wid` | `wid`, not tested | Linux embedding does not work |
| tauri-plugin-mpv 0.5.2 [P2] | mpv process + `wid` | not tested | |
| tauri-plugin-mpv-surface [P3] | render API, child window | render API, NSOpenGLView | never run by its author |
| Ventic [P4] | `wid`, above the page | render API below the page | |

None shows one decode in several windows, so the layer stays ours, as the plan says.

**Tauri 3 and its Chromium runtime** are alpha (3.0.0-alpha) [T2]: not something to plan on. **mpv 0.42** adds a D3D11
render API [X2], a later way to skip the CPU copy on Windows with the same layer.

## Test first

1. Windows: a solid colour in a DirectComposition visual under a Tauri window; then one swap chain in two windows.
2. macOS: one `IOSurface` in the layers of two windows, 60 frames a second, ten minutes.

Both are about the size of `src/layer_subsurface.rs` here (280 lines).

## Sources

Windows: W1 https://learn.microsoft.com/en-us/windows/win32/api/dcomp/nf-dcomp-idcompositiondevice-createtargetforhwnd ·
W2 https://github.com/tauri-apps/wry/blob/53c99f5dfa3ba5227f73ca2f45290a9c27db439d/src/webview2/mod.rs ·
W3 https://github.com/tauri-apps/tao/blob/6f7df26dc4d0654831e11b0eca0ea74447df5a9b/src/platform_impl/windows/window.rs ·
W4 https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2controller2 ·
W5 https://github.com/NFRohan/Deskemy/blob/v1.2.2/docs/player-compositing.md ·
W6 https://github.com/NFRohan/Deskemy/blob/v1.2.2/src-tauri/src/compositor.rs ·
W7 https://learn.microsoft.com/en-us/windows/win32/directcomp/bitmap-surfaces ·
W9 https://github.com/tauri-apps/wry/pull/1762 ·
W12 https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/windowed-vs-visual-hosting ·
W13 https://github.com/MicrosoftEdge/WebView2Feedback/issues/5481 ·
W14 https://github.com/MicrosoftEdge/WebView2Feedback/issues/5752 ·
W15 https://github.com/tauri-apps/tauri/issues/13270#issuecomment-6052996150 ·
W16 https://github.com/tauri-apps/tauri/issues/16341 · W17 https://github.com/tauri-apps/tauri/issues/15947 ·
W18 https://github.com/MicrosoftEdge/WebView2Feedback/issues/5669

macOS: M1 https://github.com/tauri-apps/wry/blob/53c99f5dfa3ba5227f73ca2f45290a9c27db439d/src/wkwebview/mod.rs ·
M2 https://github.com/tauri-apps/tauri/issues/10155 ·
M3 https://github.com/frameplayer/frame-player/blob/main/docs/macos.md ·
M4 https://github.com/mozilla-firefox/firefox/blob/main/gfx/layers/NativeLayerCA.mm ·
M5 https://developer.apple.com/documentation/quartzcore/calayer/contents · M6 https://developer.apple.com/forums/thread/666954 ·
M8 https://github.com/WebKit/WebKit/blob/main/Source/WTF/Scripts/Preferences/UnifiedWebPreferences.yaml ·
M9 https://bugs.webkit.org/show_bug.cgi?id=294338 ·
M10 https://github.com/WebKit/WebKit/blob/main/Source/WebKit/UIProcess/mac/PageClientImplMac.mm ·
M15 https://developer.apple.com/forums/thread/805997 · M16 https://github.com/tauri-apps/tauri/issues/15471 ·
M17 https://github.com/tauri-apps/wry/issues/1867 · M18 https://github.com/tauri-apps/tauri/issues/13415

Plugins, Tauri, mpv: P1 https://github.com/nini22P/tauri-plugin-libmpv · P2 https://github.com/nini22P/tauri-plugin-mpv ·
P3 https://github.com/mtaylor45/tauri-plugin-mpv · P4 https://github.com/ventic/ventic ·
T1 https://github.com/tauri-apps/tauri/tree/af4e56ebd66b61f1280c1f6bd912b2796b302afa/crates/tauri ·
T2 https://github.com/tauri-apps/tauri/pull/16798 · X1 https://github.com/mpv-player/mpv/blob/master/include/mpv/render.h ·
X2 https://github.com/mpv-player/mpv/blob/v0.42.0/RELEASE_NOTES
