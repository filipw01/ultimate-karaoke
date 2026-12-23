# S4 Editor audio: result

**Question:** does an own mixer give the editor sample-accurate playback, with a playhead the web view can follow?

**Answer:** yes on Linux; all three criteria pass. Windows and macOS are not tested, and someone has to listen to the
slowed-down sound.

Measured on 2026-12-16, Bazzite (Fedora 45), PipeWire 1.6.12, 60 Hz 4K screen, computer in normal use.

## Verdict

| Criterion (plan, section 7) | Result |
|---|---|
| A tone on a beat lands on the same sample as the audio at that beat | **Pass.** On a real song, 287 of 287 notes at speeds 1, 0.9, 0.8, 0.7, 0.6 and 0.5 |
| Speed 0.5–1.0 keeps the pitch | **Pass:** within 3 cents in the tests. How it sounds is for an ear to judge |
| The drawn playhead stays within one frame (16.7 ms) of the audio for ten minutes | **Pass:** at most 0.34 ms away in 35,987 frames, no drift. At jumps, the old or new place is right to within 0.7 ms, the accuracy of the check |

**Recommendation: our own time stretch** (`mixer/src/stretch.rs`, about 150 lines, no dependency). If slow chords sound too
rough, use `audio-stretch` 0.1.0 and accept beats that are a few milliseconds off.

## What was built

- `mixer/`: two stems in memory (MP3 decoded by `symphonia`, pure Rust), note tones (triangle wave), metronome, gains, loop,
  speed, scrub, seek. One output stream through the PortAudio code of S3. The same mixer renders to a WAV.
- `app/`: a Tauri 2 window. The core sends "at this time the song is at this position, at this speed" 20 times a second
  and at once after a jump. The page works out the position for each frame and draws it. It has no audio API.
- `stretch-compare/`: the comparison of time-stretch libraries.

```
cargo test --release -p editor-audio
S="$SONGS/ABBA - Dancing Queen"      # SONGS: the folder with the songs
cargo run --release --bin s4 -- prove "$S"
cargo run --release --bin s4 -- render "$S" out.wav 0.7 60 20      # speed, from second, length
cargo run --release --bin s4-playhead -- "$S" --seconds 600        # silent; closes by itself
```

## Same sample

`s4 prove` renders the whole song and looks at every note of the chart:

- The tone starts on the beat's sample: 232 of the 232 notes where the note before has died away, so the start can be seen.
- The song at that sample is the original one: 287 of 287, largest difference 1.2e-7.

The tests also cover clicks, loops (exact over six passes), seeks, changes of speed, and no allocation in the callback.
At speed 1 the stems pass through unchanged to the last bit.

## Time stretch

Every library that builds here puts beats in the wrong place at reduced speed. The tests measured how far the start of a
short sound was from its beat, and whether real music matched at 37 beats:

| | Start of a sound at 0.5×, min / median / max | Music exact at the beat, 0.5× and 0.75× | CPU per second of sound at 0.5× | Chord purity at 0.5× |
|---|---|---|---|---|
| **Own WSOLA** | **0 / 0 / 0.06 ms** | **37 of 37** | 10 ms | 15 dB |
| `audio-stretch` 0.1.0 (Signalsmith in Rust) | −7.0 / −3.3 / 0.2 ms | 0 | 16 ms | 27 dB |
| Rubber Band R3 | −7.2 / −5.4 / −3.9 ms | 0 | 93 ms | 15 dB |
| `timestretch` 0.17 | 0 / 0.4 / 1.4 ms; up to −35 ms at 0.95× | 0 | 27 ms | 21 dB |
| `wsola` crate | −4.8 / −1.7 / 1.5 ms; about +11 ms at 0.95× | 0 | 96 ms | 15 dB |

Ours is exact because it takes the sound around every scheduled beat from the exact place and bends only what lies between.
It has no delay or warm-up, so gain, loop and speed changes act at once. It is the same kind of method browsers and mpv use.

Its weak side: on steady tones the correction before a beat can be heard as a slight roughness (the worst tenth of the
measured pieces reached only 4–32 dB), and chords are less clean than with `audio-stretch`.

Not possible here: Bungee needs `cmake`; the `soundtouch`, `rubberband` and `signalsmith` crates need `bindgen`. Rubber Band
was built by hand for the comparison; its older R2 mode gave odd results that were not looked into, so it is left out.

## Playhead

Ten minutes, silent (gain 0 on the real device), with what an editor does: speeds 1, 0.5, 0.7 and 0.85, a 3.2 s loop, a seek
every 2 s. The page reported every frame; the program compared each with the audio driver's own times afterwards.

| Drawn minus heard, ms of real time | Frames | Median | 1 % … 99 % | Worst |
|---|---|---|---|---|
| Speed 1 | 17,962 | 0.29 | 0.26 … 0.31 | 0.32 |
| Speed 0.5 | 3,600 | 0.29 | 0.25 … 0.30 | 0.30 |
| Speed 0.7 in a 3.2 s loop | 3,600 | 0.27 | 0.26 … 0.27 | 0.27 |
| Speed 1 with seeks | 3,597 | 0.32 | 0.28 … 0.34 | 0.34, and two frames at a seek (below) |
| Speed 0.85 | 3,600 | 0.31 | 0.27 … 0.34 | 0.34 |
| Speed 1 again | 3,628 | 0.30 | 0.29 … 0.30 | 0.30 |

- **Drift:** none (+0.294 ms in the first minute, +0.298 ms in the last).
- **Jumps:** 48. No frame showed the old place too long. Two showed the new place 0.16 and 0.22 ms too early.
- **Accuracy of the check:** ±0.66 ms. WebKit rounds `performance.now()` to 1 ms; most of the 0.3 ms offset comes from that.
- **Messages:** 19.5 a second, sent at least 42 ms ahead, on the way for 0.3 ms (worst 24 ms).
- **Frames:** 59.9 a second; the longest gap was 62 ms. A late frame still showed the right place.
- **Stream:** 51,802 callbacks, no underflow, no allocation. The longest took 8.1 ms of the 11.6 ms available, while other
  programs were busy; in the one-minute run it was 0.3 ms.

The full output is in `local/audio/playhead-600s.txt`, every frame in `local/audio/playhead.csv` (not in git).

## Cost

- 234 s song, two stems: decoded in 0.5 s at 44.1 kHz, 2.5 s when resampled to 48 kHz; 250–270 MB of memory.
- 20 s of output: 16 ms at 1×, 121 ms at 0.7×, 155 ms at 0.5×.
- MP3 decoding agrees with ffmpeg: no shift, same length.

## Findings for `uk-audio`

1. **Force a short PipeWire cycle and ask for a 50 ms buffer.** Another program (a browser, libmpv, Ultrastar DJ) can hold
   the audio graph at 2048 frames. PortAudio's default 12 ms buffer then stops after two callbacks. The app sets
   `PIPEWIRE_QUANTUM=512/48000` first thing in `main`. Table in [S3's result](../s3-mics/RESULT.md).
2. **Messages must carry two times:** when the position is heard (about a buffer ahead of now), and when the last jump is
   heard. The page shows the message before the jump until then. Without the second time, the first version showed the
   old place for one frame too long at most jumps, because the driver asks for blocks in pairs and a reader can miss one.
3. **The driver's times jitter**, so the core smooths them (`clock.rs`) before they are sent.
4. **`symphonia` does not decode Opus** as used here. YouTube's WebM audio would have to be MP3, AAC, FLAC or WAV for the editor.
5. Memory could be halved with 16-bit samples. Not needed for one song at a time.

## Open: please check

1. **Listen** (files in `local/audio/listen/`, not in git): `mix-tones-clicks-1.wav`, `-0.7.wav`, `-0.5.wav`. Tones and
   clicks should sit exactly on the singing. Then compare `own-WSOLA-pinned-0.5.wav` with `audio-stretch-0.5.wav`. Is ours good enough to edit by?
2. **Watch and listen:** from this folder, with `S` as above,
   `cargo run --release --bin s4-playhead -- "$S" --seconds 60 --loudness 0.1`. Notes should light up as their tones sound, also
   after the jumps.

**Not tested:** Windows, macOS; the time from drawing to light (the compositor and the screen add their delay after the
measured moment); the delay of speakers or HDMI beyond what the driver reports; screens other than 60 Hz; a hidden or minimised window.
