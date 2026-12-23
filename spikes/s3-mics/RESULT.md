# S3 Microphones: result

**Question:** can a Rust core do what Ultrastar DJ's audio layer does for microphones?

**Answer:** yes on Linux, for everything that could be measured here. Keep PortAudio. Two checks are open and only a
person can do them: voices in the two SingStar mics (they were switched off), and Windows exclusive mode.

Measured on 2026-12-16, Bazzite (Fedora 45), PipeWire 1.6.12, system PortAudio 19.7.0-devel.

## Verdict

| Criterion (plan, section 7) | Result |
|---|---|
| A SingStar dongle's two mics stay separate on all systems | **Linux: channels pass, voices open.** Both receivers opened at once; left and right are different signals (they differ in 91–93 % of frames, and in 100 % through PipeWire, though see finding 2). The mics were off, so this compares noise. **Windows, macOS: not tested** |
| Tone to recognised note within DJ's ≈ 60 ms | **Pass in-process:** DJ's own test gives 60.0 ms, the same as in DJ. Median over all positions of the tone: 48–51 ms. **Through the air: open** (no mic was on) |
| A recorded sample sequence gives the same score every run | **Pass for the pitches:** 100 of 100 runs identical to the last bit. The scorer is not ported here |
| Nothing in the callback allocates, locks or logs | **Pass:** 0 allocations, counted by a global allocator in the tests and in every live run. No locks or logging in that code (by reading, not by a tool) |

**Recommendation: PortAudio**, loaded at runtime and shipped with the app, as DJ does. Not `cpal`.

## What was built

A port of DJ's `Dsp/`, `Mics/`, `PortAudio/`, `MonitorMixer` and `LatencyTest` with their tests, about 1,600
lines and a 250-line command line. 35 tests pass. They were committed before the code. DJ's Windows-only device test is not ported, and the two monitor tests
about opening the output lazily are not either (the app decides that).

```
cargo test --release
cargo run --release -- devices
cargo run --release -- delay
cargo run --release -- replay
cargo run --release -- capture 3 "#000654321"      # part of a device name is enough
cargo run --release -- engine 5 "#000654321" "#000123456"
cargo run --release -- air pipewire:NODE=$(pactl get-default-sink) "#000654321" left 1 0.1 5
```

The last two numbers of `air` are the trials and, optionally, the output buffer in ms (`… left 1 0.1 5 100`).
`capture` writes WAVs to `local/audio/`. `cargo test` needs no devices.

## Numbers

**Tone start to recognised note** (window 2048, analysis every 33 ms, median of 5, A4 unless noted):

| How | Min | Median | Max |
|---|---|---|---|
| DJ's test: 48 kHz, 480-frame blocks, tone at sample 48,000 | | 60.0 ms | |
| Sample time, tone moved over the 33 ms grid, 48 kHz, 128–1024 frames | 32 ms | 48–51 ms | 74 ms |
| The same at 44.1 kHz | 34 ms | 43–51 ms | 76 ms |
| 110 Hz / 880 Hz, 480 frames | 39 / 27 ms | 55 / 40 ms | 68 / 56 ms |
| Real time, device thread + analysis thread, 256 / 512 / 1024 frames | 39 / 43 / 43 ms | 57 / 58 / 67 ms | 68 / 72 / 81 ms |
| Real driver path without air: PortAudio → PipeWire sink → its monitor → PortAudio, from the trigger | 99 ms | 99 ms | 102 ms |

The last row adds the output and input buffers of PipeWire (7 of 7 tones recognised, played inaudibly at 0.001). It is
what DJ's calibration would show for a speaker and a mic without delay of their own.

**Cost:** 0.3 ms per analysis and player every 33 ms. The longest input callback took 107 µs; most runs stayed under
20 µs. No overflow in any run (the longest was 3 s).

## Devices on this machine

| Device | PortAudio | Tested |
|---|---|---|
| Two Sony wireless SingStar receivers (`1415:0020`), one per USB port, 2 channels each, 8–48 kHz | `Wireless Mic #000654321: USB Audio (hw:0,0)` and `#000123456 … (hw:4,0)`, 44.1 kHz by default | Both at once, left and right to four players; noise floor −74 to −78 dBFS, two 0.3 s tones at 0.06 not heard: mics off |
| Onboard ALC897, line/mic and second input | `hw:3,0`, `hw:3,2` | Open; nothing plugged in |
| HDMI output (default sink) | by name: `pipewire:NODE=<sink>` | Yes |

## Findings for `uk-audio`

1. **List one host API on Linux.** Fedora's PortAudio also has a PulseAudio host API. It listed the devices twice and
   folded the two receivers into one device with 4 inputs. The spike lists ALSA only, as DJ's own library does.
2. **A mic that another program uses disappears from the list**; it is not shown as busy (PortAudio probes by opening).
   DJ would say "missing". **Corrected on 2026-12-17:** this said that the same mic could be recorded through PipeWire
   at the same time. It cannot: while one program has the device itself, PipeWire cannot open it, and its session manager
   moved the stream to the default source, so the *other* receiver was recorded. What works is a mic PipeWire itself
   holds, in stereo, with its channels separate, 20 ms later (`crates/uk-audio/PORTING.md`, "A microphone in use").
3. **Device names carry the card number** (`hw:4,0`), which can change after replugging. PipeWire's source names do
   not. DJ's ids have this weakness too; match the saved mic by the part before `(hw:`.
4. **The gate depends on the block size.** It works per callback block, and ALSA delivers 1–96 frames here. The same
   recording in other block sizes changed 22–51 of 1,818 smoothed notes (1–3 %). Replay is exact only with the same
   blocks. A gate over fixed 256-frame pieces would remove this; it is a change of DJ's behaviour, so decide it
   when porting the scorer.
5. **The live analysis runs on a timer**, so two live performances are never compared bit for bit. A recording made for
   tests has to keep the samples and the analysis positions.
6. Rust allows sharing between the callback and the analysis only through atomics or a ring. That splits DJ's
   `MicPipeline` in two (`MicInput` for the callback, `MicPipeline` for the analysis); nothing else had to change.

7. **A small output buffer can starve on PipeWire.** The whole graph runs at the longest cycle any program holds. A
   browser, libmpv or the running Ultrastar DJ can hold it at 2048 frames (43 ms), also while silent. PortAudio's
   default output buffer here is 12 ms. Measured with the cycle at 2048 frames, 3 s each:

   | Output buffer | Result |
   |---|---|
   | 12 ms (default) | Dead: 2 callbacks, then nothing |
   | 35 ms | Half the callbacks, 34 underflows |
   | 46, 70, 100, 150 ms | Fine, no underflows |

   `PIPEWIRE_QUANTUM=512/48000`, set by the app before it opens a stream, forces a short cycle while that stream
   plays. Loopback delay with another program's 2048 frames: 363 ms with a 100 ms buffer, 99 ms with the short cycle.
   The mic monitor and sync clicks need it. DJ's monitor probably has this fault too; it was not tested with DJ's
   own PortAudio library.

## Why not `cpal` (0.18.2)

- It does not build here: `alsa-sys` needs `alsa.pc` and the ALSA headers (`alsa-lib-devel`).
- Its WASAPI code opens streams in shared mode only. DJ needs exclusive mode so a SingStar dongle is not mixed down to
  mono. This alone decides it.

## Open: please check

**Mics, 5 minutes, Linux.** Switch on both mics of one receiver and run, from `spikes/s3-mics`:

1. `cargo run --release -- engine 8 "#000654321"`. Sing into one mic only. Only one player should show voiced
   analyses. Repeat with the other mic. Then the other receiver (`#000123456`).
2. Hold a mic near the speaker and run the `air` command above. Expect 5 of 5 tones and a median near 100 ms plus the
   speaker's own delay. DJ's **Calibrate** with the same speaker and mic should agree within about 20 ms. If it says
   "heard 0", raise the gain (the `1`) or the loudness (the `0.1`).

**Not tested:** Windows (the exclusive-mode code follows DJ's but was never compiled there), macOS, unplugging while a
stream runs, a driver that hangs on a real device (only simulated), long runs. **Not built:** sending
pitch samples to the web view. [S4](../s4-editor-audio/RESULT.md) measured that path with playback positions: 0.3 ms.
