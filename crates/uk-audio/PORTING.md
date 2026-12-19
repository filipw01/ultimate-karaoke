# Porting `UltrastarDJ.Audio` to `uk-audio`

> **Status:** Current · **Last updated:** 2026-12-17

All sound that goes through our own hands: microphones, the monitor mix, calibration, and the editor's playback. The song
on the stage is libmpv's. From Ultrastar DJ: `src/UltrastarDJ.Audio`, and the device poll of `AudioInputService` of the app.
From the spikes [S3](../../spikes/s3-mics/RESULT.md) and [S4](../../spikes/s4-editor-audio/RESULT.md): the numbers behind the
decisions below, and the editor's mixer. The rules of the port are those of [`uk-core`](../uk-core/PORTING.md).

Run: `cargo test` and `cargo clippy --all-targets` in `crates/`; no device is needed and nothing sounds. With virtual
outputs and microphones on a sound server of its own, silent, half a minute in all:
`tools/heavy.sh tools/own-sound.sh cargo test -p uk-audio -- --ignored --test-threads 1 --nocapture device_tests::on_own_sound`.
The tests named `owners_hardware_…` open the owner's real speakers and microphones: no script runs them, only the owner's
word does.

## Files

| C# | Rust (`src/`) |
|---|---|
| `IAudioBackend.cs` | `backend.rs`; callbacks also get the block's time |
| `PortAudio/PortAudioBackend.cs` | `port_audio/backend.rs` (devices, opening), `stream.rs` (callback), `names.rs` (sinks, ids), `ffi.rs` (declarations; PortAudioSharp there) |
| `PortAudio/AlsaCaptureCards.cs` (DJ's 0a3a20b) | `port_audio/capture_cards.rs`: which microphones the kernel has, read while streams are open |
| `PortAudio/DeviceWatchdog.cs` | `port_audio/watchdog.rs` |
| `Dsp/SampleRing.cs`, `Dsp/YinDetector.cs`, `Dsp/SoftLimiter.cs` | `dsp/sample_ring.rs`, `dsp/yin_detector.rs`, `dsp/soft_limiter.rs` |
| `Mics/MicPipeline.cs` | `mics/mic_input.rs` (the callback's half), `mics/mic_pipeline.rs` (the analysis) |
| `Mics/MicEngine.cs` | `mics/mic_engine.rs` |
| `Monitor/MonitorMixer.cs`, `SyncClicks.cs`, `LatencyTest.cs` | `monitor/` |
| App: the poll and `IsHidden` of `Services/AudioInputService.cs` | `mics/device_watch.rs`; assigning and toasts stay with the app |
| `tools/MicSmoke` | `tests/audio/device_tests.rs` |
| – | `port_audio/sound_server.rs`: PipeWire's source for a microphone it holds |
| – | `mics/recorder.rs`: a mic into a WAV file, between two moments |
| – | `editor/`: mixer, time stretch, playback with positions, decoding, waveform peaks, pitch of a file |
| – | `realtime.rs` (proof that callbacks do not allocate), `clock.rs`, `wav.rs` |

## Tests

| C# | Rust (`tests/audio/`) | Ported | Added |
|---|---|--:|--:|
| `DeviceWatchdogTests.cs` (7) | `device_watchdog_tests.rs` | 7 | 0 |
| `DspTests.cs` (13) | `dsp_tests.rs` | 13 | 0 |
| `MonitorMixerTests.cs` (12, with DJ's c2d43ac) | `monitor_mixer_tests.rs` | 12 | 1 |
| `SoftLimiterTests.cs` (3, the same) | `soft_limiter_tests.rs` | 3 | 0 |
| `SoundServerSinkTests.cs` (5) | `sound_server_sink_tests.rs` | 5 | 3 |
| `AlsaCaptureCardsTests.cs` (3) | `capture_cards_tests.rs` | 3 | 3 |
| `MicEngineTests.cs` (4) | `mic_engine_tests.rs`; its `MarkLost` is ours from the watch's side | 3 | 9 |
| `SyncClicksTests.cs` (2) | `sync_clicks_tests.rs` | 2 | 0 |
| `PortAudioBackendTests.cs` (2) | `device_tests.rs` (only when asked for) | 2 | 9 |

New, because there were none: `device_watch_tests`, `latency_test_tests`, `mic_gate_tests`,
`microphone_in_use_tests`, `realtime_tests`, `recorder_tests`, `score_determinism_tests` (a recording scores the same every time and whatever the
driver's block size) and everything in `editor/`.

## Different on purpose

| What | C# | Here | Why |
|---|---|---|---|
| Noise gate | Judges each callback's block | Judges 480 frames, counted from the stream's start | ALSA delivers 1–96 frames at a time: the gate then cuts inside a vibration, and the same voice scores differently every time. 480 is the block of DJ's own tests, at which the results are DJ's to the last bit (`mic_gate_tests`) |
| – in the pitch | – | The gate is applied when the window is read. The part of a block that is not full yet is judged by the last 480 frames | No delay added, and the result depends on the samples alone |
| – in the monitor | – | The same for the part of a block at the callback's end | No delay added |
| Level and "gated" for the meter | Of the last callback | Of the last complete 480 frames | The same quantity the gate cuts |
| `MicPipeline` | One object, used by two threads | Two halves | Rust wants to know who owns what |
| `MicEngine`, `MonitorMixer` | `Start`/`Stop` | `MicEngine::start` gives a running one, dropping it stops it | Nothing to forget |
| Events of `MicEngine` | Two events; the engine cannot be stopped from one | One `on_event`: analysed, lost, back | – |
| A microphone that drops out | Opened again by the engine when the kernel has it | The same, once a second; until then its singer is silent in score and speakers. One that is away at the start is waited for too | – |
| Two devices of one name | – | The second is "… (2)", and each keeps its id while the other is away. Two missing at once are not guessed | The same id for both would open one twice |
| Device ids on Linux | ALSA's name with "(hw:4,0)" | Without it; `find` takes DJ's ids too | The number depends on the order of plugging in: a saved mic was gone after a restart |
| Devices on Linux | All of the PortAudio that came with DJ (ALSA only) | ALSA's only | Fedora's PortAudio also lists PulseAudio's: everything twice, and two dongles of one model as one |
| A name of the sound server's | Output only | Input too, for a source | Tests without air |
| A microphone another program holds | Missing from the list | Listed with the reason; heard through PipeWire if that has it | See below |
| PipeWire | Whatever cycle runs | `use_short_pipewire_cycle`; without it 50 ms of buffer | See below |
| Output not audible | Stays closed: its callback's garbage collector made the song click | Stays closed | No collector, but still a stream nobody needs |
| A panic in a callback | Silence from then on, logged | The same | – |
| Blocks of more than 4096 frames | The rest is dropped | Done in parts | No gap in what the scorer hears |
| Latency test | `Task`, loudness fixed at 0.8 | Blocks its thread; loudness is a field | The app has its own threads; tests are quiet |
| Logging | `ILogger` | `log`, never from a callback | – |

## The library

PortAudio is loaded at runtime: `$UK_PORTAUDIO`, then next to the program (macOS: also `../Frameworks`), then the
system's. Run here with Fedora's and with the one Ultrastar DJ ships (`org.k2fsa.portaudio.runtime` 1.0.6, which has all
three systems; on Linux it needs the libraries of ALSA and JACK, and PipeWire brings its own of the latter).

In a debug build this crate should still be optimised (`[profile.dev.package.uk-audio] opt-level = 3` in the workspace):
the tests take 6 s instead of 193, and the editor's callback at reduced speed stays far from its limit.

## PipeWire's cycle

PipeWire runs a device at the cycle its programs ask for. While a program with a long one plays (2048 frames: browsers,
libmpv), an ALSA client with a short buffer gets no data in time, **and never recovers as long as that program plays**.
DJ's monitor opens its output just like that: beside such a program it got 195 of 344 callbacks in four seconds, with 49
drop-outs, and calibration did not hear its tone. So:

- The app calls `port_audio::use_short_pipewire_cycle()` first in `main`. It sets `PIPEWIRE_QUANTUM=512/48000` for this
  process, if it is not set, and the device then runs at 512 frames while we have a stream open.
- Without the call, every stream through the sound server gets at least 50 ms of buffer. The editor always has that. A
  hardware device opened directly ("(hw:…)") keeps its own short buffer.

- With our cycle an output gets at least two blocks of it (21 ms at 48 kHz). Measured with silent outputs: at 512 frames
  one block was enough, at 1024 one block ran at 61 % of its speed with 46 underflows and two were fine, at 2048 two failed
  and four were fine. Two is the lower limit at our cycle with one to spare. (DJ's d42387a makes its buffer longer instead.)
- An output that ran below 90 % of its speed says so in the log when it closes (`LineStats::speed`).

`on_own_sound_the_monitor_runs_beside_a_program_with_a_long_cycle` and, with `PIPEWIRE_QUANTUM=512/48000`,
`on_own_sound_an_output_with_the_shortest_buffer_runs_at_full_speed` in `device_tests.rs` check it.

## A microphone in use

ALSA gives a hardware device to one program at a time, and PortAudio lists only what it can open: a receiver a browser, Zoom
or PipeWire holds was missing from the list, and its player's showed as not connected. Now `AudioBackend::input_access` says
for every microphone the kernel has how it can be had:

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
(`pa_linux_alsa.c: OnExit: Assertion 'data' failed`); the one DJ ships reports an error. PortAudio calls a silent stream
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

The peaks are those of today's editor (750 a second, left channel). The pitch line and the vocal trace use the detector
the game listens with, on the same grids as today.

## Not tested here

- **Windows and macOS**: the code for WASAPI (its devices only, inputs in exclusive mode and otherwise shared), for the
  output's block of 512 frames and for finding the library is DJ's, written over and not run. The watchdog exists for
  macOS; its tests use a driver that is made up.
- A real receiver dropping out and coming back, and two dongles of one model without a serial number in their name. That the
  kernel's names are those of PortAudio's list is checked (`the_kernels_names_are_those_of_the_list`).
- Through PipeWire: a voice, a receiver unplugged while it runs, and PulseAudio instead of PipeWire.
- How it sounds: the monitor, the time stretch, the tones.
