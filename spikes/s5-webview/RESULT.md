# S5: does Solid 2 in the system's web view carry the interface?

**Answer: yes on this machine (Fedora, KDE, Wayland, WebKitGTK 2.54.3).** Frames, lists, keys, text entry and the
bridge to Rust all hold, without any environment variable. Two things are not settled: the canvas was measured over a
transparent page, not over playing video (that is S1), and nothing was measured on Windows, macOS, Ubuntu or an actual
2020 laptop.

| Criterion (plan) | Verdict | Measured |
|---|---|---|
| 30,000 rows scroll smoothly | **Pass** | 59.9–60.2 frames/s at every speed, no frame over 25 ms, no blank row |
| Canvas with two note lanes over video, 60 frames/s at 1080p on a 2020-class laptop | **Pass on a stand-in, video still open** | Weak integrated GPU and two cores: 60.0 frames/s for a minute, 1 of 3600 over 25 ms |
| Space arrives once | **Pass with injected keys**; the owner's keyboard is still to be tried | 10 presses, 10 `keydown`, in all nine set-ups |
| Text entry with an input method | **Pass** | Japanese, Korean, Polish AltGr and dead keys |
| Typed bridge (from the task) | **Pass** | Types generated; 60 messages/s: median delay 0.4 ms, jitter p99 0.7 ms |

Versions: Tauri 2.13.1, `solid-js` and `@solidjs/web` 2.0.5, `@solidjs/vite-plugin` 3.0.1, TypeScript 7.0.2, Vite
8.4.4, `tauri-specta` 2.0.0-rc.30, GTK 3.24.52. Notes for writing Solid 2 code: [SOLID2-NOTES.md](SOLID2-NOTES.md).

## What was built

One Tauri window with four pages and a menu:

- **table**: 30,000 generated songs, own virtual scrolling, search while typing, six sortable columns ([table.tsx](src/table.tsx))
- **canvas**: 1920×1080, two note lanes, sung fill, lyrics sweep in Polish, English, Japanese, Hindi and Thai, page transparent ([game.ts](src/game.ts))
- **keys**: counts every key event, also as GTK sees it, and has a text field ([keys.tsx](src/keys.tsx))
- **bridge**: commands, events and channels with generated types ([bindings.ts](src/bindings.ts))

`keyinject/` presses keys and the wheel through the compositor, and works only inside a nested test session.

## How to run

```sh
cd spikes/s5-webview
export CARGO_HOME=$PWD/local/cargo-home       # optional
lock="flock ../../local/locks/heavy.lock nice -n 10"
$lock npm ci && $lock npm run build
(cd src-tauri && flock ../../../local/locks/heavy.lock cargo build --release -j 6)
src-tauri/target/release/s5-webview            # menu, for trying by hand
$lock tools/final.sh                           # all the numbers below, about 10 minutes
src-tauri/target/release/s5-webview --export-bindings   # writes src/bindings.ts
```

`tools/final.sh` opens three windows on the real screen for about two minutes in total; the rest runs in a nested session.

## Frames

"Page" counts animation frames, "painted" counts what GTK put on the window. Script is the time our code takes per
frame. Quiet machine (load under 10, mostly from the runs before).

| Where | Canvas, 60 s | Table: slow / fast / every row new in every frame |
|---|---|---|
| Real screen (4K, 120 Hz, page scale 2), RX 9070 | 60.0 page, 60.0 painted; p99 18 ms, 0 of 3600 over 25 ms (painted: 2) | 59.9 / 59.9 / 59.9 |
| Integrated Radeon 610M (2 units), nested 1080p | 60.0, 60.0; p99 18 ms, 1 of 3600 | 60.2 / 60.2 / 60.1 |
| The same on two processor cores | 60.0, 60.0; p99 18 ms, 1 of 3600 | 60.2 / 60.1 / 60.1 |

- Script per frame: canvas 0.3 ms on average (max 4 ms on the real screen), table 0.4–0.7 / 1.2 / 3.0–3.3 ms. The budget is 16.7 ms.
- The integrated GPU is busy 31–51 % of the time with the canvas. That is what is left for video under it.
- Searching while typing: 7 ms on average, at most 10 ms, from key to updated rows.
- First sort by title, artist or album 27–59 ms, by a number or language 5–16 ms; later sorts are immediate (the order is kept).
- Wheel scrolling (injected, on a busy machine): 58.7 frames/s, no blank row.
- With all sixteen cores loaded by other work (load 25–30): canvas 59.3–59.9 frames/s, 13–56 of about 3,600 frames over
  25 ms. The table with every row new fell to 55–59 frames/s.

**How close is this to a 2020 laptop?** The 610M has two compute units. From general knowledge, not from a
measurement, I place it near Intel's UHD graphics of that time and below Iris Xe or Ryzen laptops; its memory is faster.
The processor is the weak point of the comparison: two cores of a Ryzen 7 9700X are much faster than a 2020 laptop's. If one is three times slower, script takes about 1 ms per canvas frame and 10 ms for
the worst table case, which still fits.

**60, not 120.** WebKit draws at about 60 frames a second also on a 120 Hz screen. That is a setting
(`PreferPageRenderingUpdatesNear60FPS`). It can be switched from Rust, but in the run with it off the canvas stayed at 60.
I did not look further, since 60 is the target.

**Warm the fonts.** The first use of each script loads its font. On a busy machine that cost up to 53 ms per script and
frames of 120–170 ms in the middle of a song; drawing each script once before the song (`warmUp`) removed them.

**Draw directly.** Keeping the lanes in a second canvas brought nothing measurable. `<Repeat>`, the list recipe in Solid's
documentation, is clearly slower than reusing rows (measured on a busy machine: 13.5 against 8.3 ms script, 43 against 58
frames/s with every row new).

**Environment variables: none needed.** Two that are often recommended were tried on the dedicated GPU; both also hold 60:
`WEBKIT_DISABLE_DMABUF_RENDERER=1` (about three times the processor time for the canvas: 618 against about 200 ms per second in the other nested runs)
and `WEBKIT_SKIA_ENABLE_CPU_RENDERING=1`. They are a fallback for machines with driver trouble, not a default.

## Keys

Injected through a nested KWin, so they take the way a keyboard's keys take from the compositor on.

| | Result |
|---|---|
| Space, 10 presses | 10 `keydown`, 10 `keyup`: Wayland, Xwayland, IBus through GTK and through KWin, page blocked for 350 ms at a time, with and without `preventDefault`, focus moved inside the handler |
| Space held 1.2 s | 1 `keydown`, then 16 with `repeat = true` (from 600 ms, every 40 ms), 1 `keyup` |
| Click on a canvas with `tabindex` | It gets the focus and the keys |
| Click on a canvas without `tabindex` | The focus goes to the page; keys still reach a listener on `window` |
| Space while a button has the focus | The button is clicked **and** the global shortcut runs |

Rules for the app:

1. Shortcuts listen on `window`, ignore `event.repeat`, and call `preventDefault`.
2. They do nothing while `event.isComposing` or `keyCode === 229`: an input method's keys arrive as "Unidentified".
3. A button must not keep the focus where Space means "play", or the shortcut ignores Space on buttons.
4. **No key handlers or menu shortcuts on the GTK side.** WebKit hands every key the page did not consume back to GTK, so
   GTK sees it twice. This may be where the Creator's double Space came from (its workaround is at
   `creator/frontend/src/components/Step4Editor.svelte:6910`). In the page itself I could not reproduce a double Space.

Text entry, typed and compared: Japanese "日本語あい" (Anthy) and Korean "한글 " (Hangul), both through GTK's IBus module and
through KWin; Polish "ąłźŁ" with AltGr; "é ć" with dead keys.

## Bridge

**`tauri-specta` 2.0.0-rc.30 works with Tauri 2.13** and needs at least that. It is a release candidate, so pin it and its
companions exactly (`specta =2.0.0-rc.29`, `specta-typescript =0.0.16`). Changing a Rust type breaks the TypeScript build,
as it should (tried). Two gaps, both closed in [main.rs](src-tauri/src/main.rs) (`specta_builder`):

- Floats come out as `number | null`. `enable_lossless_floats()` makes them `number`; the core must then never send NaN or infinity.
- `Channel<Response>` (raw bytes) refers to a type it does not declare; one raw line adds it.

60 messages a second for 4 seconds while the canvas draws, integrated GPU, quiet machine. Delay is from sending in Rust to
the callback in the page; the clocks were matched with 200 round trips (drift 0.35 ms), and the page's clock has steps of
1 ms, so values below that are only statistically meaningful.

| | Delay median / p99 | Jitter p99 / max |
|---|---|---|
| Channel, small message | 0.44 / 0.8 ms | 0.7 / 0.7 ms |
| Event, small message | 0.69 / 4.7 ms | 5.9 / 10.9 ms |
| Channel, 4 kB | 0.6 / 1.3 ms | 4.3 / 5.7 ms |
| Channel, 16 kB JSON / raw bytes | 0.6 / 2.3, 1.0 / 1.6 ms | 3.7, 1.7 ms |
| Channel, 500 messages/s | 0.25 / 1.2 ms | 1.0 / 5.0 ms |

- Every message arrived, in order, in every run.
- Cost of one message: 6–13 µs in Rust to send. In a flood of 5,000 messages, 11 µs each from end to end. At 60/s all
  processes together used 26 ms more processor time per second, so about 0.4 ms per message including the wake-ups.
- A command and its answer: 0.1 ms on average, 1 ms at most.
- With the machine fully loaded by other work, p99 was 12.7 ms for the channel. So the view has to extrapolate from the timestamp in the
  message, as the plan says, and not draw "what came last".
- **Use channels for the clock and meters**, events for rare things. Raw bytes are not needed at these sizes.

## To check by eye and hand (about five minutes)

Start `src-tauri/target/release/s5-webview` from `spikes/s5-webview`. Nothing closes by itself. Use the Close button, or on the canvas Alt+F4; then start it again for the next page.

1. **Keys and text entry**: click "Reset counts", **then click the blue area** (otherwise Space presses the reset button
   again). Press Space ten times, not too fast. Expected: `keydown` 10, repeats 0, `keyup` 10. "GTK presses" shows 20;
   that is the doubling described above and does not matter. Then hold Space for a second: one more `keydown`, the rest
   under repeats.
2. Click the purple area and press Space: counted once again.
3. In the text field type "ąćęłńóśźż", and something with your own input method if you use one.
4. **Song table**: scroll with the wheel, the touchpad and by dragging the scrollbar. Look for blank rows and stutter.
   Type in the search field.
5. **Canvas**: watch for a minute. Look for tearing, jumps of the notes, and whether the lyrics sweep runs evenly.

## Not tested

- The canvas **over playing video** (S1), and video decoding plus canvas on one weak GPU.
- A real 2020 laptop, Intel or NVIDIA graphics, fractional scaling of a laptop screen.
- Windows (WebView2), macOS (WKWebView), Ubuntu and its older WebKitGTK, GNOME, a real X11 session (only Xwayland).
- A physical keyboard, Fcitx, Chinese input, touchpads, screen readers.
- Tearing and evenness as an eye sees them: the numbers say when frames were painted, not how they look.
- Runs longer than one minute.

## Proposals for the plan

- Keep the plan's choice: Solid 2, canvas in the web view, clock over a channel with extrapolation.
- S1 should put this canvas ([game.ts](src/game.ts), no dependencies) over its video and repeat the minute on the integrated GPU
  (`DRI_PRIME=pci-0000_0e_00_0`). That closes the open half of the second criterion.
- Add "warm the fonts before a song" and the four key rules to the interface work.
