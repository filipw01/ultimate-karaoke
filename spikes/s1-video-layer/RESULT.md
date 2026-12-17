# S1: can libmpv's video lie under a transparent web view, in three windows from one decode?

**Answer: yes on Linux: on this machine (Fedora, KDE, Wayland, WebKitGTK 2.54) and under Ubuntu 26.04's GNOME Shell in a container.** One decoder feeds a rectangle in the main window
and two fullscreen displays. The web page above stays sharp and clickable, and its canvas holds 60 frames a second, also
on the integrated GPU. The plan's criterion as a whole is **not** met yet: nothing was run on Windows or macOS.

| Criterion (plan) | Verdict | Measured |
|---|---|---|
| A local video in the main window and two displays at once | **Pass** | Every frame shown in all three windows on the real 4K screen (483 of 483 at 1080p60, 8 s) |
| A YouTube video the same way | **Pass, a whole song** | 213 s at 25 frames/s with sound, played to its end: 5276 of 5276 frames in each window. Earlier, 20 s at 720p60: 1207 of 1207 |
| One download in the logs | **Pass** | One lookup, one video and one sound stream opened for three windows |
| Web content on top stays sharp and clickable | **Pass** | Clicks sent through the compositor reach the button and the see-through area in all windows; page missing in none of about 115 captures per layer |
| Resizing | **Pass with a cosmetic flaw** | The video trails the window edge by a few pixels, rarely up to 22, over a dark backdrop |
| Fullscreen | **Pass** | Maximised and fullscreen captures correct; the displays ran fullscreen in the nested session |
| Fedora, Wayland | **Pass** | |
| Fedora, X11 (Xwayland only) | **Works, with a widget instead** | No subsurfaces there. `cairo` showed every frame at 58–59.5 canvas frames/s; `gl` lost about a tenth and the canvas fell to 38–39 |
| Ubuntu 26.04, GNOME, Wayland | **Pass, headless** | See "GNOME" below. Not on a real Ubuntu machine |
| Windows 10/11, macOS 14+ | **Not tested** | Proposal with sources: [WINDOWS-MACOS.md](WINDOWS-MACOS.md) |
| S5's open half: game canvas over playing 1080p video, weak GPU | **Pass** | 60.0 frames/s for a minute, 0 of about 3,600 over 25 ms |

## Recommendation per system

| System | Layer | Fallback |
|---|---|---|
| Linux, Wayland | **Wayland subsurface** below the GTK window (`--layer subsurface`) | GtkGLArea (`gl`) |
| Linux, X11 | **cairo** widget: every frame arrived | Start the app under Wayland |
| Windows | DirectComposition visual on the window, below WebView2. *Not run* | Child window below; frames in the page |
| macOS | Layer-hosting view below the WKWebView, IOSurfaces as content. *Not run* | CAMetalLayer |

Frames in the page (`page`) are the last resort everywhere: they work, but cost twice the processor time.

**Two decisions for the app that came out of the measurements:**

1. **On Linux send mpv's sound to `pipewire`, not to `pulse`.** DJ's device list prefers `pulse`. With it, mpv hands out
   frames unevenly and a third of a 60 frames/s video is never shown (table below). At 30 frames/s the damage is small.
2. **Read YouTube in bounded pieces ourselves**, see below. Some addresses refuse mpv's own way of asking, and only our own
   reader can go on with a new address in the middle of a song.

## What was built

A Tauri 2.13 program with up to three windows, libmpv loaded at runtime, and four interchangeable layers.

- **Decode and frames**: mpv's software renderer draws BGRA into a pool of eight slots, at most 1280×720 (DJ's cap). All windows read the same memory ([frames.rs](src/frames.rs), [mpv.rs](src/mpv.rs)).
- **`subsurface`**: the pool is shared with the compositor, which scales and mixes it itself. Nothing is copied per window, and GTK and WebKit do not redraw for a video frame. It takes no input ([layer_subsurface.rs](src/layer_subsurface.rs)).
- **`gl`, `cairo`**: a GTK widget under the web view. **`page`**: the frames go into the page and WebGL draws them ([layer_widget.rs](src/layer_widget.rs), [view.js](ui/view.js)).
- **YouTube reader**: pieces of 1 MB through libmpv's stream callback ([ytstream.rs](src/ytstream.rs)).
- **`bench/`**: an invisible KWin of its own with virtual monitors, injected clicks and captures.

No key handling on the GTK side, as S5 asks. The layer has none.

## How to run

```sh
cd spikes/s1-video-layer
export CARGO_HOME=$PWD/target/cargo-home      # optional
lock="flock ../../local/locks/heavy.lock nice -n 10"
$lock cargo build --release -j 6
target/release/s1-video-layer --layer subsurface --windows 3 --seconds 15 --media ../../local/media/test_1080p30.mp4
$lock bench/nested.sh 3 bench/look.sh look "" --layer subsurface --windows 3 --fullscreen-displays --seconds 10   # captures in out/
$lock bench/nested.sh 3 bench/resize.sh resize --layer subsurface --windows 3 --fullscreen-displays --seconds 24     # resizing, gaps
$lock bench/igpu.sh g-30 --labels display1 --layer subsurface --seconds 60 --media $PWD/../../local/media/test_1080p30.mp4
$lock bench/sound.sh       # nested: YouTube in three windows, sound on B, preview on A (virtual outputs)
$lock bench/pace.sh p pulse $PWD/../../local/media/test_1080p60.mp4   # frame pace with a sound output (null, pulse, pipewire)
```

It closes after `--seconds`, is silent unless `--audio-device` is given, and writes `--report <file>.json`. Test videos are
in `local/media/` (not in git). Each YouTube video is looked up once and the answer kept there until it expires.

## Numbers

Processor load is in percent of **one** core. "Shown" comes from the compositor (`wp_presentation`) for `subsurface`, from
GTK's painting for the widgets.

### Layers on the real screen (4K, 120 Hz, RX 9070, three windows, 720p30, 8–10 s)

| Layer | Frames shown per window | Canvas frames/s | App / WebKit / compositor |
|---|---|---|---|
| no video | – | 59.6–60 | 22–28 / 18–20 / 11–15 |
| **subsurface** | **303 of 303** | **58.8–59.1** | 59 / 29 / 32 |
| gl | 287–288 of 302, one stall of 433 ms | 47–50 | 76 / 27 / 33 |
| cairo | 160–220 of 302 | 14–20 | 103 / 12 / 25 |
| page | 293–296 of 302 | 47 | 135 / 116 / 25 |
| X11 gl | 272–277 of 303 | 38–39 | 30 / 15 / 13 |
| X11 cairo | 302–303 of 302 | 58–59.5 | 31 / 23 / 17 |

Xwayland ran at scale 1, so fewer pixels: do not compare its rows with the Wayland rows. Other work ran on the machine
during some runs; differences of ten points in load mean little.

`subsurface` with other videos, same screen:

| Video | Decoding | Frames shown | Canvas frames/s | App / WebKit / compositor |
|---|---|---|---|---|
| 720p30 | processor | 241 of 241 | 57.4–59.8 | 55 / 28 / 24 |
| 1080p30 | Vulkan | 242 of 242 | 59.1–59.9 | 71 / 31 / 26 |
| 1080p60 | Vulkan | 483 of 483 | 59.0–59.2 | 58 / 21 / 19 |
| 1080p60 | processor | 483 of 482 | 59.9–60 | 74 / 21 / 18 |

No decoder or output drops in any of them. From finished frame to light on the screen: 15–23 ms (median).

### S5's game canvas over the video, integrated GPU (Radeon 610M), 60 s each, nested 1080p

| Video under it | Canvas frames/s | p99 / max | Over 25 ms | Video frames shown | iGPU busy | App / WebKit |
|---|---|---|---|---|---|---|
| none (S5's own: 60.0, p99 18, 1 of 3600) | 60.0 | 18 / 18 ms | 0 of 3602 | – | 27 % | 6 / 7 |
| **1080p30** | **60.0** | **18 / 20 ms** | **0 of 3604** | 1800 of 1802 | 30 % | 25 / 8 |
| 1080p30, two processor cores | 60.0 | 19 / 24 ms | 0 of 3608 | 1802 of 1804 | 23 % | 17 / 8 |
| the same, decoded by the processor | 60.0 | 21 / 36 ms | 3 of 3610 | 1804 of 1805 | 35 % | 31 / 12 |
| 1080p60 | 60.0 | 18 / 18 ms | 0 of 3604 | 3602 of 3602 | 35 % | 43 / 8 |
| 1080p60, two cores, decoded by the processor | 60.0 | 22 / 31 ms | 6 of 3604 | 3597 of 3599 | 36 % | 50 / 11 |
| 1080p30, all three windows | 60.0 each | 18 / 19 ms | 0 of 3603 each | 1799–1800 of 1802 | 58 % | 33 / 21 |

This closes S5's second criterion on the same stand-in for a 2020 laptop that S5 used, with the same reservation: two cores
of a Ryzen 7 9700X are much faster than such a laptop's. Which of the two GPUs did the Vulkan decoding was not checked;
the rows decoded by the processor do not depend on that.

### Sound output and frame pace (nested, three windows, `subsurface`)

| Video | Sound through | Shown per window | Time between frames from mpv, median / p99 |
|---|---|---|---|
| 1080p60 | none | 724 of 724 | 16.7 / 17.5 ms |
| 1080p60 | **pipewire** | 722–724 of 723 | 16.7 / 17.4 ms |
| 1080p60 | **pulse** | **457–462 of 687**, 37 more dropped by mpv | 19.2 / 38.9 ms |
| 1080p60 | pulse, `pulse-latency-hacks=yes` | 473–477 of 688 | 17.7 / 36.1 ms |
| 1080p60 | pulse, `pulse-buffer=50` | 557–607 of 723 | 16.5 / 34.9 ms |
| 1080p30 | pulse | 362 of 362, some a refresh late | 33.3 / 34.8 ms |
| 1080p30 | pipewire | 362 of 362 | 33.3 / 33.4 ms |
| YouTube 720p60 | pulse | 446–477 of 677 | 17.4 / 35.0 ms |
| YouTube 720p60, plus the preview player | pipewire | **1207 of 1207** | 16.7 / 16.7 ms |

Measured on virtual outputs, because no real one was connected by then. My reading: mpv times frames by the sound clock, and
its `pulse` output reports that clock in coarse steps. A real sound card may behave better; check it before relying on either.

### Clicks, captures, resizing (nested, three 1080p monitors)

- Clicks on the button and on the see-through area arrived in all three windows: Wayland with all four layers, X11 with the three it has.
- About 115 captures of two displays per layer, looking for a missing page: none for `subsurface`, `gl`, X11 `gl` and X11 `cairo`. One earlier X11 `gl` capture did lack the page. Seen once, cause unknown.
- Resizing, gap between video and window edge: at most 6 px in 9 captures with three windows; mostly 0–4, at most 22 px in 225 captures with one. X11 `gl`: mostly up to 64 px, once 347.
- In a run with a long resize the main window skipped 72–99 of about 724 frames; the two displays lost 0–1.
- Hiding and showing the window brings the video back.

## GNOME (Ubuntu 26.04, in a container)

GNOME Shell 50.1, headless, three virtual 1080p monitors, WebKitGTK 2.52.6, mpv 0.41, GTK 3.24.52, the real GPU. The program
built on Fedora runs there unchanged. `gnome/all.sh` repeats everything (image: `podman build -t uk-gnome gnome`).

| Run | Frames shown per window | Canvas | Delay, median |
|---|---|---|---|
| `subsurface`, 720p30 | 543 of 543 | 60 fps | 11–15 ms |
| `subsurface`, 1080p60 with the game canvas | 1193 of 1206 | 60 fps | 12 ms |
| `subsurface`, scale 1.5, one window | 362 of 362 | 60 fps | 13 ms |
| `gl`, 720p30 | 362 of 362 | 60 fps | 1–11 ms |
| `cairo`, 720p30 | 362 of 362 | **44–57 fps**, more than one core | 15–21 ms |
| X11 (Xwayland) `cairo` | none lost | 62 fps | 2 ms |
| X11 (Xwayland) `gl` | 1 lost | 58 fps | 9 ms |

- **Clicks** on the button and on the see-through area arrive in all three windows.
- Captures are correct: windowed, maximised, fullscreen, hidden and shown again, and in GNOME's overview.
- **Resizing:** the main window skipped 108 of 723 frames, the displays none. While it shrinks, the dark backdrop sticks out
  at the right and bottom: the backdrop has to change together with the window (a synchronised subsurface). Not done here;
  it goes into the crate.
- Not seen: a real screen, a real Ubuntu installation, NVIDIA.

## YouTube: what it lets through

Four lookups in total. The last three used yt-dlp 2026.12.06 (the Creator's copy), minutes apart.

| Lookup | Served |
|---|---|
| Film `aqz-KE-bpKQ`, yt-dlp 2026.10.21, no JavaScript runtime | Only bounded pieces, only the first 60–76 s. Everything else 403, also an hour later |
| Song `dQw4w9WgXcQ`, 2026.12.06, Node | Everything: with and without an end, all the way to the end |
| The film again, 2026.12.06, Node | Everything, the end too |
| The film again, 2026.12.06, no runtime | Everything, the end too; yt-dlp warns that this way is deprecated |

- **The song plays to its end**: three windows, sound as the second track on B, preview on A. 30 pieces, none refused.
- The one-minute limit belonged to that first lookup. Whether the older yt-dlp or YouTube's mood caused it is unknown;
  a missing runtime did not. So it can come back, and the app has to cope with it.
- With today's addresses mpv's own download would work too. Pieces are still right: they work with both kinds of address.
- mpv reads a whole song ahead, so an address that expires (after about 6 hours) matters only after a long pause or a seek.
  An address with a changed expiry time gets 403. A really expired one was not tried.

**What DJ's "retry on 403" has to become.** DJ starts the song again after a failed load. The reader does it itself:

- At the start: 403 or a server error means forget the kept lookup, look up again, at most twice, half a second apart.
- In mid-song: the same, then go on **at the same byte** with the new address, if it is the same quality and size.
- Network errors are no refusal: ask again with the same address, with growing pauses.
- If it fails for good, picture and sound both end with an error. Never a picture that goes on in silence.

## To check by eye (about five minutes)

From `spikes/s1-video-layer`, after the build. Each command closes by itself and is silent.

1. `target/release/s1-video-layer --layer subsurface --windows 3 --seconds 40 --media ../../local/media/test_1080p60.mp4`
   Look for tearing, flicker, and uneven movement in each of the three windows. The text on top has to be sharp.
2. In the same run, drag the main window's corner, maximise it and restore it. A thin dark edge while dragging is expected;
   the desktop showing through is not.
3. Click the button in each window; its counter goes up.
4. With a second screen connected: add `--fullscreen-displays`. The two displays fill the screens. (It covers the screen for those 40 seconds.)
5. The game canvas over video: `--labels display1 --canvas game --seconds 60`. Do the notes run evenly?
6. With a sound output connected, hear it once: add `--audio-device auto --volume 30`.

## Not tested

- **Windows, macOS, a real Ubuntu machine, a real X11 session.**
- Real second and third screens, screens with different refresh rates, unplugging a screen.
- Intel and NVIDIA graphics, a real 2020 laptop.
- Runs longer than four minutes; suspend and wake.
- A YouTube address that expires or is refused in mid-song, for real.
- Fractional scaling only on the real screen (1.7), by numbers and not by eye.
- Nobody has looked at it: everything above is from counters and captures.

## Proposals for the plan

- S1 on Linux/Wayland: go, with the subsurface. Keep `gl` as the fallback and `--layer` as a setting.
- Windows next, then macOS; first tests are at the end of [WINDOWS-MACOS.md](WINDOWS-MACOS.md).
- Keep yt-dlp current: the app should update its own copy, and use a JavaScript runtime where one exists.
- Prefer `pipewire/` over `pulse/` in the ported device list, after one check on a real sound card.
- Windows on Wayland cannot be placed at a position. Choose a display with `fullscreen_on_monitor`.
