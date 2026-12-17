# S2: can two libmpv players use two sound devices at once?

**Answer: yes, on this machine (Fedora, PipeWire 1.6, mpv 0.41) and on virtual outputs.** All seven items of DJ's list
pass, with the sound measured at the outputs. Two limits: no second real output and no multichannel interface exist here,
and YouTube served only the first minute of the test video then. A later lookup played a whole song ([S1's result](../s1-video-layer/RESULT.md)).

| DJ's item (`docs/02-media-engine.md`) | Verdict | Measured |
|---|---|---|
| 1. YouTube: sound on B, picture in the main and two display windows, one download | **Pass** | 20 s: 1207 of 1207 frames in each of three windows, sound on B, one lookup, one stream each for picture and sound |
| 2. An mp3 in the preview on A at the same time | **Pass** | The mp3's 330 Hz tone: 0.043 on A, 0.0001 on B. Pausing A leaves B playing |
| 3. mp3 + YouTube picture within 50 ms after 3 minutes | **Pass with a local video**; YouTube for 25 s only | 180 s: 37 ms at the end, median 15, p99 40, highest 63 ms; 4 of 3560 samples over 50 |
| 4. Pause, resume, seek keep both together | **Pass** | Paused 16 ms apart; within 50 ms again after 0.9 s (resume) and 0.4–1.1 s (seek) |
| 5. Change the game's device mid-song | **Pass** | Sound on A after 52 ms, B silent, picture stays at 60 frames/s |
| 6. Meters follow the music on both | **Pass** | Preview meter 0.0324 / 0.0207, at the output 0.0323 / 0.0207; game 0.0492 / 0.0483 against 0.0483 / 0.0475 |
| 7. `#VIDEOGAP:19.5`: clock 0.0 at 19.5 s in the file | **Pass** | 0.0 at 19.5; clock error median 10, p95 25, highest 30 ms; never backwards |
| Channel pairs on a multichannel interface (plan) | **Pass on a virtual 6-channel output** | Pairs 1–2, 3–4, 5–6: sound on exactly those two, left is left |
| Output unplugged mid-song (extra) | **Pass** | The song keeps moving; the sound returns once another output is chosen |

Numbers are from mpv's `pipewire` output. The same list on `pulse` also passes, 16 of 16 checks each.

**Use `pipewire`, not `pulse`, on Linux.** DJ's list offers `pulse` first. Sound is equally good, but with `pulse` a third of
a 60 frames/s video is never shown ([numbers](../s1-video-layer/RESULT.md#sound-output-and-frame-pace-nested-three-windows-subsurface)).
Sync is also a little tighter with `pipewire`: over 25 s median 9 against 21 ms. This was measured on virtual outputs; check
it once on a real one.

## What was built

A command-line program that shares S1's libmpv wrapper.

- **Clock** ([clock.rs](src/clock.rs)): DJ's `MediaGameClock` and `ClockFollower`, ported with the clock's tests.
- **Devices** ([devices.rs](src/devices.rs)): DJ's Linux filter with its tests. Here mpv lists 25 devices and the filter offers two.
- **Bench** ([bench.rs](src/bench.rs)): makes temporary virtual outputs, records what arrives at them, and looks for the test tone.

13 unit tests pass.

## How to run

```sh
cd spikes/s2-audio-routing
export CARGO_HOME=$PWD/../s1-video-layer/target/cargo-home   # optional
lock="flock ../../local/locks/heavy.lock nice -n 10"
$lock cargo build --release -j 6 && $lock cargo test -j 6
target/release/s2-audio-routing devices
UK_AO=pipewire $lock target/release/s2-audio-routing accept --drift 180   # 5 minutes, nothing is heard
$lock ../s1-video-layer/bench/sound.sh                                  # item 1 with three windows
```

`accept` writes `out/accept.json` and removes its virtual outputs at the end.

## What the app should take over

- **Two separate players**, each with its own `audio-device`. Nothing is shared between them.
- **Picture follows sound** as in DJ: small speed changes, a seek only for large errors. In three minutes it needed 4 speed changes and no seek.
- **Meters are polled** every 50 ms from mpv's `astats` filter; change notifications for it are not reliable.
- **YouTube sound is a second track** (`audio-files`), not DJ's EDL: libmpv does not call our piece-wise reader from inside an EDL.
- **An external picture needs `cache=yes`** set by hand, since mpv does not recognise our own address scheme as a network source.

## What the numbers do not say

- Drift is the difference between the positions the two players report. The delay of the screen and of the loudspeakers comes on top; S1 measured 15–23 ms from finished frame to screen.
- Item 3's highest values (63 ms with `pipewire`, 73 with `pulse`) are short peaks: 4 and 6 of about 3,550 samples.

## To check by ear (about three minutes)

Needs a connected output; a second one (headphones, USB) makes it the real test.

1. `target/release/s2-audio-routing devices`: are both outputs listed, with names you recognise?
2. `target/release/s2-audio-routing real`: about four quiet seconds on the default output.
3. With two outputs, from `spikes/s1-video-layer`, with the two names from step 1:
   `target/release/s1-video-layer --layer subsurface --windows 3 --seconds 30 --media yt:aqz-KE-bpKQ --volume 30 --audio-device <B> --preview ../../local/media/test_tone.mp3 --preview-device <A>`
   The film is heard on B only, the tone on A only. (This makes a new YouTube lookup once the kept one has expired.)
4. Unplug B while it plays: the picture goes on.

## Not tested

- **Two real outputs, a USB or Bluetooth device, a real multichannel interface.** During the final runs no real output was connected at all, so `real` was not run.
- `#VIDEOGAP` and the three-minute drift with YouTube, because of the one-minute limit of that lookup. Not repeated since.
- Windows (WASAPI) and macOS (CoreAudio): device names, channel pairs and switching differ there. DJ passes their device lists through unfiltered, and so does the port.
- A system without PipeWire.
