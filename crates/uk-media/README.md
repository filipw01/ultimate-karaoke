# uk-media

Plays a song: its sound on one output, its picture for a layer of the window, and the time the game is scored by. libmpv
does the work and is loaded at run time, so building needs no headers. What came from Ultrastar DJ and what is
different: [PORTING.md](PORTING.md).

## How the app calls it

Once, at start:

```rust
// Asked at the start of every lookup, so an updated yt-dlp is used at once.
let youtube = YouTubeResolver::new(move || YtDlp { path: yt_dlp.program(), js_runtime: js.clone() });
let factory = Arc::new(MpvPlayerFactory::new(&[app_library_dir], youtube)?);
let game = Arc::new(MediaChannel::new(ChannelKind::Game, factory.clone(), move |event| {
    let _ = events.send(event); // on a player's thread: pass it on, do nothing else
}));
let preview = Arc::new(MediaChannel::new(ChannelKind::Preview, factory, on_preview_event));
```

**One factory for all channels**: preview and game then share one YouTube lookup.

For every song, on a thread of its own, because `load` and `unload` wait for mpv and for YouTube:

```rust
let mut media = SongMedia::of(&song);
media.instrumental_path = instrumental;            // only if there are separated stems
let plan = resolve(&media, 720)?;                  // the six media cases
game.load(plan, &cancel)?;                         // ready, paused at the start
game.play();
let clock = game.clock();                          // Arc<dyn GameClock>: 0 is where the notes count from
```

- A new `load`, `unload` or `cancel.cancel()` ends a load that still runs; it returns `MediaError::Cancelled`.
- Read the clock as often as you like, also from several threads. It never goes backwards while the song plays. After
  `unload` an old clock stands still.
- `seek` takes the clock's time, not the file's.
- Everything but `load` and `unload` returns at once.
- A picture or an instrumental that fails does not stop the song; the log says so. An error of the song itself comes as
  `PlayerEvent::Error`; show `PlaybackError::explain(&raw)`.
- `load` is ready when the sound is. It waits at most 1.5 s more for a picture of its own; a slower one joins the song
  when it comes, also a running one.

The picture, for the page:

```rust
game.on_picture(move |state| tell_page(state));    // once per song, on the channel's thread
game.picture();                                    // the same, asked
game.set_picture_ahead(true);                      // between songs: the loaded song's picture moves, silent
game.play();                                       // back to the song's first frame; sound and clock as without it
```

- `PictureState::Shown`: the first frame is out, so the picture lies behind the page now: fade it in. A local video is
  shown some 60 ms after its load began (the owner's 455 videos: median 59 ms, at most 219 ms), before the song starts.
- `PictureState::None`: the song will have no picture (it has none, or its file cannot be opened). Stop waiting and show
  the cover's colours.
- `PictureState::Waiting`: no song, or its picture is still on its way.
- Ahead of the start, a picture of its own (cases 2 and 3: a sound file with a video or a YouTube picture) plays from
  where the song begins and after `AHEAD_LOOP_SEC` (60 s) from there again. A picture that comes with the sound (cases 4
  and 6) stands on its first frame: moving it would move the song's clock. `seek` before the start ends it too.

Outputs:

```rust
let offered = game.list_audio_devices();                       // "auto" first
let device = outputs::find_saved(&saved_id, &offered);         // also finds DJ's saved `pulse/…`
game.set_routing(&device.id, 6, 2);                            // channels 3–4 of 6; also in mid-song
```

The latency of `auto` is that of `outputs::system_default_output(&offered)`.

## The picture, with `uk-video-layer`

Both crates know only `uk-core`, so the app joins them. It wraps a frame:

```rust
struct Picture(Arc<uk_media::Frame>);

impl uk_video_layer::Frame for Picture {
    fn size(&self) -> (usize, usize) { (self.0.width, self.0.height) }
    fn stride(&self) -> usize { self.0.stride }
    fn seq(&self) -> u64 { self.0.seq }
    fn bytes(&self) -> &[u8] { self.0.bytes() }
    #[cfg(target_os = "linux")]
    fn shared_memory(&self) -> uk_video_layer::SharedMemory<'_> {
        let (file, len) = self.0.shared_memory();
        uk_video_layer::SharedMemory { file, len, offset: self.0.offset() }
    }
}
```

and for every place that shows the picture, on the main thread:

```rust
let layer = VideoLayer::attach(&window, &web_view, setting)?;
let picture = layer.picture();
let sink = picture.sink();
let subscription = game.frames().subscribe(move |event| match event {
    FrameEvent::Frame(frame) => sink.show(Arc::new(Picture(frame.clone()))),
    FrameEvent::SourceChanged => sink.clear(),
});
```

Keep `layer`, `picture` and `subscription` with the window; when it closes drop `subscription` first. The subscription outlives the
songs. When the page moves its hole: `picture.set_rect(…)`.

## Checking it

`cargo test -p uk-media`: no sound, no network. `mpv_player_tests` use the system's libmpv and `ffmpeg`, and say so and
pass without them.

Whether vocals and instrumental stay together is also recorded, on a silent output that the tests make and take away
(PipeWire with `pactl` and `parec`, a minute). They make outputs, so they run on a sound server of their own
([`tools/own-sound.sh`](../../tools/README.md)) and refuse to run without it:

```
../tools/own-sound.sh cargo test -p uk-media --test media -- recorded_ --ignored --test-threads=1
```

Ultrastar DJ's seven acceptance items on virtual outputs (Linux, nothing is heard, 5 minutes, ends by itself; inside
`own-sound.sh` too):

```
../tools/own-sound.sh cargo run --release -p uk-media --example accept -- --media ../local/media --youtube <id> --drift 180
```

It never asks YouTube for a lookup: `yt_<id>.json` in that folder is an answer of `yt-dlp -J`, valid for about six hours.
Without `--youtube` a local video stands in. `UK_AO=pulse` takes the other sound route.

Measured on 2026-12-17 (Bazzite, libmpv 0.41, PipeWire), all passed:

| Item | Result |
|---|---|
| YouTube on B, picture to three subscribers | 201 frames each in 8 s of 25 frames/s; 1 lookup, 2 streams, 0 refusals |
| mp3 on A at the same time | its tone on B: 0.0007, on A 0.027 |
| mp3 with the YouTube picture, 180 s | apart by 17 ms (median and highest), never over 50 ms |
| play, pause, resume, two seeks | within 50 ms after at most 0.3 s |
| another output in mid-song | the song does not stop, 25.0 frames/s |
| meters | within 0.04 dB of what arrives at the output |
| `#VIDEOGAP:19.5` | clock 0.000 at 19.500 s in the file |
| channels 1–2, 3–4, 5–6 of 6; output unplugged in mid-song | passed |
