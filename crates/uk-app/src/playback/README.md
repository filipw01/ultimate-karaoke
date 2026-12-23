# Playback

Songs from Load to the scores, the preview in the DJ's headphones, the music between the songs and their pictures. The
round itself is [`stage`](../stage.rs); this puts a song on it and tells it what happened to the file.

## How the app starts it

```rust
let media = Media::new(Arc::new(MpvPlayerFactory::new(&[library_dir], youtube)?));
// `media` is the desk's list of speakers too.
let show = Show::start(Parts { speakers: media.clone(), .. }, on_event);
let playback = Playback::start(media.clone(), show.stage.clone(), missing_drive, on_playback_event);
let music = Music::start(&media, &playback, settings.background_music, is_measuring, songs, on_music_changed);
```

- `missing_drive(&Song) -> Option<String>`: the name of the song's drive if it is not plugged in now.
- `is_measuring()`: the desk calibrates or runs the sync test. `songs()`: what the music may choose from, without songs that
  are marked broken or hidden or whose drive is missing.
- The callbacks come from any thread, also from inside a call: pass them on and return.
- At the end drop `music`, then `playback`, then the show. When `playback` is gone no player is left (about 0.25 s for a song
  that plays).

## What calls what

| In the app | Here | |
|---|---|---|
| Load, double click, next in the queue | `playback.load(&row, \|\| resolve(...))` | Blocks: a thread of its own. `resolve` is the app's `loading.rs`. Loading another song ends this one with `Cancelled`: say nothing then |
| Cancel | `playback.cancel_load()` | |
| Take the song off | `playback.unload()` | Blocks shortly. Refused while it is sung |
| Faders | `playback.set_track_gains(v, i)` | |
| Player card | `playback.view()` with `stage.view()` | After `PlaybackEvent::Changed` |
| The song broke off | `PlaybackEvent::Stopped` | The scores are on the screens already |
| Preview | `playback.preview()`: `listen` (a song's page), `load_video` (no song yet, for the editor), `toggle`, `seek`, `close`, `view` | Pause it when the game fills the window |
| Calibrating | keep `music.hold()` until it is over | Silent at once |
| Library, marks or drives changed | `music.library_changed()` | |

`Problem` has what the dialog needs: `reasons`, `details`, and whether to mark the song (`is_of_the_song`), to point to yt-dlp
(`yt_dlp_may_help`) or to explain YouTube's pause once (`youtube_paused`).

## Pictures

```rust
let layer = VideoLayer::attach(&window, &webview, None)?;      // on the main thread
let picture = layer.picture();                                 // one for each hole of the page
let pass = playback.show_on(picture.sink());                   // or playback.preview().show_on(…)
```

One pass per hole, for all songs. Drop it before the layer. A hole that comes in mid-song gets the last picture at once.
The stage's message says `hasVideo` from the first picture on; until then, and for songs without a video, the page draws
`view().backdrop` (its background, else its cover).

## Ported from Ultrastar DJ

| DJ (`App/Services`) | Here |
|---|---|
| `PlaybackService.cs`, the loading half | `loader.rs`, `on_stage.rs`, `song.rs` |
| `MediaService.cs` | `media.rs` |
| `LoadFailureService.cs`, the words | `problem.rs` |
| the player of `PreviewViewModel.cs` | `preview.rs` |
| `BackgroundMusicService.cs` (`ff2053f`) | `music.rs` |
| which frames go to which hole | `screens.rs` |

DJ has no tests for these, so all in `tests/playback` are new. Different on purpose:

- A song with separate tracks starts with both faders at 1, as it was recorded. In DJ the instrumental starts at 0.
- A song that is sung again starts at its `#START`; DJ goes to 0.
- A song that is loading cannot come back after another one was chosen, not even when the old one is just being rewound.
- The music looks ten times a second whether it may play, instead of listening to five services.

`examples/playback.rs` plays a song with the real player and a recorded voice, compares the scores of several rounds and
checks that nothing is left after a stop in every state.
