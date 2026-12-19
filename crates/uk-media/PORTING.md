# Porting `UltrastarDJ.Media` to `uk-media`

> **Status:** Current · **Last updated:** 2026-12-17

From Ultrastar DJ: `src/UltrastarDJ.Media`. From the spikes [S1](../../spikes/s1-video-layer/RESULT.md) and
[S2](../../spikes/s2-audio-routing/RESULT.md): the reasons behind most of the differences below. The rules of the port are
those of [`uk-core`](../uk-core/PORTING.md). How to use and check it: [README.md](README.md).

## Files

| C# | Rust (`src/`) |
|---|---|
| `IMediaPlayer.cs`, `MediaTypes.cs` | `player.rs`, `types.rs` |
| `MediaPlan.cs` | `plan.rs` |
| `MediaChannel.cs` | `channel.rs` |
| `MediaGameClock.cs`, `ClockFollower.cs` | `clock.rs`, `follower.rs` (`FollowRule` is the arithmetic, without a thread) |
| `FrameBus.cs`, `FrameBuffer.cs` | `frames.rs` |
| `MpvPlayer.cs`, `MpvPlayerFactory.cs` | `mpv/player.rs`, `mpv/mod.rs` |
| `Native/LibMpv.cs`, `NativeLibraryLoader.cs`, `CLocale.cs` | `mpv/api.rs` |
| `OutputKinds.cs`, `SystemDefaultOutput.cs`, the device list of `MpvPlayer.cs` | `outputs.rs`, `windows.rs` |
| `PlaybackError.cs` | `playback_error.rs` |
| `YouTubeStreams.cs` | `youtube/streams.rs`, `youtube/resolver.rs` |
| `StreamRetry.cs` | `youtube/reader.rs`, `mpv/stream.rs` (another way, see below) |
| App: `Services/MediaService.cs` | stays with the app |

## Tests

| C# (52) | Rust (`tests/media/`) | Ported | Added |
|---|---|--:|--:|
| `AudioDeviceListTests.cs` (6) | `audio_device_list_tests.rs` | 6 | 1 |
| `FrameBufferTests.cs` (1), `FrameBusTests.cs` (3) | `frame_bus_tests.rs` | 4 | 4 |
| `MediaChannelTests.cs` (1) | `media_channel_tests.rs` | 1 | 10 |
| `MediaGameClockTests.cs` (9) | `media_game_clock_tests.rs` | 9 | 2 |
| `MediaSourceResolverTests.cs` (9) | `media_source_resolver_tests.rs` | 9 | 3 |
| `OutputKindsTests.cs` (1) | `output_kinds_tests.rs` | 1 | 0 |
| `PlaybackErrorTests.cs` (6) | `playback_error_tests.rs` | 6 | 1 |
| `StreamRetryTests.cs` (1) | `src/youtube/reader_tests.rs`: refusals are told by the HTTP status | 1 | 10 |
| `YouTubeStreamsTests.cs` (15) | `youtube_streams_tests.rs`; not `MpvUrl_TwoStreams_IsAnEdlWithByteLengths`, there is no EDL any more | 14 | 3 |

New: `two_tracks_tests.rs` (three of its tests record what is played, see README), `follow_rule_tests.rs`, `sound_position_tests.rs`, `mpv_player_tests.rs` (the real libmpv with a `null` output). `FrameBufferTests` checked that
a frame stays readable while the buffer is made anew; here the same is checked of slots.

## Different on purpose

| What | C# | Here | Why |
|---|---|---|---|
| Sound server on Linux | PulseAudio first | PipeWire first; `find_saved` finds DJ's saved `pulse/…` | Through `pulse` mpv gets the time in coarse steps and hands out frames unevenly: a third of a 60 frames/s video was never shown |
| YouTube's two streams | One EDL address | The sound as a second track of the picture | The EDL stopped or failed on addresses that answer bounded requests only |
| Downloading them | FFmpeg; during a load `StreamRetry` finds a 403 in mpv's log and loads again; nothing helps in mid-song | Our reader: pieces of 1 MB; a refused or expired address is replaced, also in mid-song, up to twice a song | The song goes on at the same place, and the rule looks at the HTTP status, not at a log line |
| mpv's own yt-dlp hook | On, for a player without a resolver | Off | One lookup per song is only true if nobody else asks |
| Position | mpv's last report | The report and its age (`Report`) | An mp3 reports every 64 ms, a video once per frame. Without the age the clock stood still for 50–150 ms whenever it was read rarely, and the picture followed it |
| Position of a song whose video is also its sound (only YouTube, or only a local video) | mpv's `time-pos` | The sound's, `audio-pts` (`SoundPosition`); without one, `time-pos` less what it was last ahead | With a picture `time-pos` is the picture about to be shown, 33 to 42 ms ahead of what is heard: the words and the scoring ran that much early (decision D20). **A `#GAP` somebody set by ear in DJ for such a song is about 35 ms late here.** A song with a sound file of its own has a player without a picture: nothing differs |
| A seek | Old reports still count | The position is the new one at once; reports before mpv's `PLAYBACK_RESTART` are ignored, and the state is `Buffering` | The picture went back and forth |
| The follower | Corrects always | Not while either side buffers, nor for 3 steps after a seek | Seeks upon seeks on a slow line |
| A new load | Waits for the one before | Ends it | A DJ who picks another song does not wait 60 s |
| The song fails to load | The picture's load goes on | Ended too | Same |
| mp3 without picture, background and cover | Background `Cover` | `None` | There is no cover to show |
| Vocals and instrumental as separate files | Two players; the follower keeps the second within 50 ms of the first | One player for both (`LoadOptions::second_audio`): mpv joins the files, and a filter of ours holds a volume for each and mixes them | Two players begin 11 to 64 ms apart and stay so, and each file holds some of the other's sound: with both faders up it was heard twice. Now they are in step to the sample. A fader is heard after some 0.2 s (mpv's sound buffer) instead of at once, but without a click |
| The picture while the song loads | The load waits for it | The load waits 1.5 s more at most; a later picture joins the song. `PictureState` says when it is shown, or that there is none | The sofa screen (D21) fades a late video in and shows the cover's colours without one, instead of keeping the song waiting |
| Before a song starts | The picture stands | `set_picture_ahead`: the song's own picture plays silent; `play` takes it back to the song's first frame | The between-songs screen shows the next song moving (D21). The sound's player and the clock are not touched |
| The level of such a song | The vocals', before the faders | The mix's, after the faders | It is what is heard, before the volume |
| Frames | A buffer made anew for each size | 8 fixed slots of 1280×720 in one shared file | The Wayland compositor reads them where they are |
| Channel | `async` | `load` and `unload` block | No async runtime in this crate |

## Gaps

- **Nothing was run on Windows or macOS**; the Rust code passes `cargo check` for both. On Windows that goes for
  `windows.rs` above all, whose declarations are by hand: the system's default output (COM) and the kind of a speaker
  (registry). macOS does not say its default output here; the caller uses PortAudio's, as in DJ.
- If one of YouTube's streams fails for good, what is cached still plays; then the song ends with an error.
