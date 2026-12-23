# uk-audio

> **Status:** Current · **Last updated:** 2026-12-24

All sound that goes through our own hands: microphones, the monitor mix, calibration, and the editor's playback. The song
on the stage is libmpv's ([`uk-media`](../uk-media/README.md)). The experiments [S3](../../spikes/s3-mics/RESULT.md) and
[S4](../../spikes/s4-editor-audio/RESULT.md) have the numbers behind the decisions below.

Run: `cargo test` and `cargo clippy --all-targets` in `crates/`; no device is needed and nothing sounds. With virtual
outputs and microphones on a sound server of its own, silent, half a minute in all:
`tools/heavy.sh tools/own-sound.sh cargo test -p uk-audio -- --ignored --test-threads 1 --nocapture device_tests::on_own_sound`.
The tests named `owners_hardware_…` open the owner's real speakers and microphones: no script runs them, only the owner's
word does.

## Decisions

| What | How | Why |
|---|---|---|
| Noise gate | Judges 480 frames, counted from the stream's start, not each callback's block | ALSA delivers 1–96 frames at a time: a gate over those cuts inside a vibration, and the same voice scores differently every time (`mic_gate_tests`) |
| – in the pitch | Applied when the window is read. The part of a block that is not full yet is judged by the last 480 frames | No delay added, and the result depends on the samples alone |
| – in the monitor | The same for the part of a block at the callback's end | No delay added |
| Level and "gated" for the meter | Of the last complete 480 frames | The same quantity the gate cuts |
| A microphone's two halves | `mic_input.rs` in the callback, `mic_pipeline.rs` for the analysis | Each thread owns its own |
| `MicEngine` | `start` gives a running one, dropping it stops it | Nothing to forget |
| A microphone that drops out | Opened again when the kernel has it, looked for once a second; until then its singer is silent in score and speakers. One that is away at the start is waited for too | Nobody has to touch the computer |
| Two devices of one name | The second is "… (2)", and each keeps its id while the other is away. Two missing at once are not guessed | The same id for both would open one twice |
| Device ids on Linux | ALSA's name without "(hw:4,0)"; `find` takes ids with it too | The number depends on the order of plugging in: a saved microphone would be gone after a restart |
| Devices on Linux | ALSA's only | Fedora's PortAudio also lists PulseAudio's: everything twice, and two dongles of one model as one |
| A name of the sound server's | For outputs and for sources | Tests without air |
| A microphone another program holds | Listed with the reason; heard through PipeWire if that has it | See below |
| PipeWire | `use_short_pipewire_cycle`; without it 50 ms of buffer | See below |
| Output not audible | Stays closed | A stream nobody needs |
| A panic in a callback | Silence from then on, logged | The app goes on |
| Blocks of more than 4096 frames | Done in parts | No gap in what the scorer hears |
| Latency test | Blocks its thread; loudness is a field | The app has its own threads; tests are quiet |
| Logging | `log`, never from a callback | A callback must not wait; `realtime_tests` prove that none allocates |

## The library

PortAudio is loaded at runtime: `$UK_PORTAUDIO`, then next to the program (macOS: also `../Frameworks`), then the
system's. Run here with Fedora's and with
`org.k2fsa.portaudio.runtime` 1.0.6, which has all three systems; on Linux it needs the libraries of ALSA and JACK, and
PipeWire brings its own of the latter.

In a debug build this crate should still be optimised (`[profile.dev.package.uk-audio] opt-level = 3` in the workspace):
the tests take 6 s instead of 193, and the editor's callback at reduced speed stays far from its limit.

## PipeWire's cycle

PipeWire runs a device at the cycle its programs ask for. While a program with a long one plays (2048 frames: browsers,
libmpv), an ALSA client with a short buffer gets no data in time, **and never recovers as long as that program plays**.
Measured beside such a program: 195 of 344 callbacks in four seconds, 49 drop-outs, and calibration did not hear its tone. So:

- The app calls `port_audio::use_short_pipewire_cycle()` first in `main`. It sets `PIPEWIRE_QUANTUM=512/48000` for this
  process, if it is not set, and the device then runs at 512 frames while we have a stream open.
- Without the call, every stream through the sound server gets at least 50 ms of buffer. The editor always has that. A
  hardware device opened directly ("(hw:…)") keeps its own short buffer.

- With our cycle an output gets at least two blocks of it (21 ms at 48 kHz). Measured with silent outputs: at 512 frames
  one block was enough, at 1024 one block ran at 61 % of its speed with 46 underflows and two were fine, at 2048 two failed
  and four were fine. Two is the lower limit at our cycle with one to spare.
- An output that ran below 90 % of its speed says so in the log when it closes (`LineStats::speed`).

`on_own_sound_the_monitor_runs_beside_a_program_with_a_long_cycle` and, with `PIPEWIRE_QUANTUM=512/48000`,
`on_own_sound_an_output_with_the_shortest_buffer_runs_at_full_speed` in `device_tests.rs` check it.

## A microphone in use

ALSA gives a hardware device to one program at a time, and PortAudio lists only what it can open: a receiver a browser, Zoom
or PipeWire holds would be missing from the list, and its player's would show as not connected. So `AudioBackend::input_access`
says for every microphone the kernel has how it can be had:

| `InputAccess` | When | What happens |
|---|---|---|
| `Direct` | The device is free, or ours | Opened directly |
| `Shared` | PipeWire has it, whoever listens there | Opened as PipeWire's source, under the same id |
| `InUse` | A program has the device itself | Listed, with that program's name where `/proc` shows it; opened as soon as it lets go |
| `Refused` | It is free, and cannot be opened all the same | Listed |

**Why PipeWire holds one.** Bazzite switches the suspending of idle sources off
(`/usr/share/wireplumber/wireplumber.conf.d/51-disable-suspension.conf`, `session.suspend-timeout-seconds = 0`): a source
that was used once stays open until it is unplugged or WirePlumber restarts. On the owner's computer it was one of our own
device tests that had used it. The other way round, a device we hold directly cannot be opened by PipeWire; if it tries
then, it gives the source up until the receiver is plugged in again.

**What it costs**, measured with `examples/mic_ways.rs` (microphones switched off, so their noise):

| | Direct | PipeWire, our cycle (512) | PipeWire, the cycle of another program (2048) |
|---|--:|--:|--:|
| Age of the newest sample, median | 0.6 ms | 20 ms | 62 ms |
| – highest | 3 ms | 27 ms | 90 ms |
| Drop-outs | 0 | 0, also beside a program that asks for 2048 | 0 |
| Left and right differ in | 93 % of frames | 92–100 % | – |

So it is the automatic second way, 20 ms later, and whoever computes the microphone's delay adds
`InputAccess::later_ms()`. Two receivers at once run in any mixture. This needs `use_short_pipewire_cycle()` at the start:
without it the third column is what a browser can do to a singer.

**A source that goes away.** WirePlumber moves a stream whose source is gone to the default one: another singer's
microphone would be recorded under this id. `use_short_pipewire_cycle` therefore also sets `PIPEWIRE_ALSA` with
`node.dont-fallback` and `node.linger`: the stream stays where it was put and is silent. Without `linger` it is destroyed,
and then a PortAudio built with assertions, as Fedora's is, **ends the whole program**
(`pa_linux_alsa.c: OnExit: Assertion 'data' failed`); `org.k2fsa`'s reports an error. PortAudio calls a silent stream
"active", so `MicEngine` opens a microphone again whose callback has not come for two looks.

**Limits.** The source's name comes from `pactl list sources`; where `pactl` is missing, the microphone is `InUse`.
A program in another user's session or a container's shows no name.

PortAudio opens every device to make its list, for a moment also those another program wants. On Linux the watch therefore
asks the kernel, and reads the list again only if something changed.

## Times

Every time is on one clock, `clock::now_us()`. The backend turns the driver's times into it: a block's `at_us` is when its
first frame is at the converter. `EditorPlayback` smooths them (drivers jitter by milliseconds) and publishes, per block,
what position is heard when, and when the last jump is heard. A page needs both: a message can be about a moment that is
still to come, and until then the playhead belongs to the message before.

## Files for the editor

Decoded: WAV, MP3, FLAC, AAC (M4A), Ogg Vorbis. Not Opus. All formats come out at the same place as the original, checked
with files made by ffmpeg. For M4A the decoder leaves the encoder's 1024 or 2112 samples of nothing in, so
`editor/mp4_start.rs` reads from the file how many there are. A raw `.aac` file does not say, and comes out late by them.

There are 750 peaks a second, of the left channel. The pitch line and the vocal trace use the detector
the game listens with.

## Not tested here

- **Windows and macOS**: the code for WASAPI (its devices only, inputs in exclusive mode and otherwise shared), for the
  output's block of 512 frames and for finding the library was never run here. The watchdog exists for
  macOS; its tests use a driver that is made up.
- A real receiver dropping out and coming back, and two dongles of one model without a serial number in their name. That the
  kernel's names are those of PortAudio's list is checked (`the_kernels_names_are_those_of_the_list`).
- Through PipeWire: a voice, a receiver unplugged while it runs, and PulseAudio instead of PipeWire.
- How it sounds: the monitor, the time stretch, the tones.
