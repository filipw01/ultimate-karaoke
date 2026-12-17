# uk-app

> **Status:** Current · **Last updated:** 2026-12-17

What the app does besides windows: microphones and outputs, the song on stage, the editor's sound. No Tauri in here, so all
of it is tested without a window and without a device. This page is for `apps/desktop/src-tauri`, which wraps it. What came
from where in Ultrastar DJ is in [PORTING.md](PORTING.md).

Try it: `cargo run -p uk-app --example sing -- ../fixtures/charts/note-types.txt --messages` sings a chart from a WAV file
through everything but the devices, and says the same score every time.

## Starting

1. **First in `main`, before anything else** (Tauri, logging, any thread):

   ```rust
   // SAFETY: there is no other thread yet.
   unsafe { uk_audio::port_audio::use_short_pipewire_cycle() };
   ```

   It sets environment variables. Without it the singers hear themselves later, and a microphone PipeWire holds can be up to
   90 ms late; after a thread has started it is unsound.

2. When the windows can be made:

   ```rust
   let show = Show::start(
       Parts {
           backend: Arc::new(PortAudioBackend::new()?),
           speakers,                       // `ports::Speakers`, by uk-media (not written yet)
           store: store.clone(),           // the settings folder
           send: Box::new(move |display, message| { /* to that display's channel */ }),
           fetch: fetch_from_engine(),
       },
       move |event| { /* see below */ },
   );
   ```

   `PortAudioBackend::new` fails where PortAudio is missing: tell the user and go on without sound. Everything in `Show`
   takes `&self` from any thread. Dropping it stops the song and closes the devices.

3. Once the page can show notices: `show.desk.warn_missing_mics()`. It says whose microphone is not plugged in; they keep it.

The types below have `specta::Type` with the feature `specta` (`uk-app = { path = "…", features = ["specta"] }`), and the
field names of the page. Errors are texts for the user in their language.

## Who owns what

- **The players belong to `show.desk`.** It loads and saves the documents `players`, `outputs` and `dj-mic`. Today
  `Party` has its own copy and saves it (`stage.rs::change_party`): both would overwrite each other. Take the players from
  `desk.players()` on `Event::PlayersChanged`, and let `set_player_active` call `desk.set_active`.
- **The playback state belongs to `show.stage`.** `Party` keeps the queue, who sings, and loading; its `transport` and
  `set_mode` become the calls below (`set_lyrics_hiding`, `set_speed_round`), and `is_singing` is `stage.view().state.can_stop()`.

## Events

`Show::start` gets one function, called on a thread of its own. It may call anything in `Show`.

| Event | What the app does |
|---|---|
| `AudioChanged` | Emits `desk.view()` (`AudioView`). An older `revision` than the last one is thrown away by the page |
| `Meters(Vec<Meter>)` | To the page, 20 a second while a microphone is open. Best through a channel, and only while a panel with meters is open |
| `PlayersChanged` | Computes who sings again and calls `stage.set_singers`; emits the party |
| `StageChanged` | Emits `stage.view()` (`StageView`: plain Rust with `uk-core`'s enums, for the party's message). On `Score`, marks the song as sung |
| `Notice(Notice)` | Shows it. `Info` or `Warning`, title, detail, and `action` when a button can do something about it (`Calibrate`: to the Audio Input panel) |

## Commands for the DJ's panels

Not `async`-marked ones return at once. **Slow** ones may take seconds and belong on a blocking thread (`away`).

| Command | Calls | |
|---|---|---|
| `audio_view()` | `desk.view()` | `PlayerView.mic_note` and `MicOption.note` say why a microphone is not simply there: shared through PipeWire (it works, 20 ms later, which is accounted for), in use by a program, cannot be opened. `PlayerView.mic_blocked`: it is one of the latter two, nothing is heard |
| `set_mic(player, mic \| null)` | `desk.set_mic` | Slow during a test. Refused if another player has it |
| `set_difficulty(player, "Easy" \| "Medium" \| "Hard")` | `desk.set_difficulty` | Refused while a song runs |
| `set_player_active`, `set_input_gain(player, db)`, `set_gate(player, db)`, `set_mix_gain(player, 0–31.6)`, `set_mix_muted` | `desk.set_active`, `set_input_gain_db`, `set_gate_db`, `set_mix_gain`, `set_mix_muted` | While a knob is dragged each call saves a small file. MIX is a factor, 1 is 100 %; above that the sum of the microphones has a limiter. `Meter.quiet` says when someone is scored but not heard, and which knob helps |
| `test_mics(players)` | `desk.test_mics` | Slow. Exactly these are open; an empty list closes them |
| `stop_tests()` | `desk.stop_tests` | When the panel closes |
| `refresh_devices()` | `desk.refresh_devices` | Plugging in is noticed by itself |
| `calibrate(player)`, `stop_calibration()` | `desk.calibrate`, `stop_calibration` | `calibrate` is slow: ten seconds. The view has its progress |
| `choose_output(channel, key)`, `set_volume(channel, 0–1)`, `set_latency(ms)` | `desk.choose_output`, `set_volume`, `set_latency_ms` | |
| `start_sync_test()`, `stop_sync_test()` | the same | Also when that panel closes |
| `set_dj_mic(mic \| null)`, `…_gain(db)`, `…_gate(db)`, `…_volume(0–31.6)`, `toggle_dj_mic(by_test)` | `desk.set_dj_mic…`, `toggle_dj_mic` | The last one is slow |

## The stage

| When | Call |
|---|---|
| A display's view is ready, also after a reload | `stage.open_display(id)` |
| Its window closes | `stage.close_display(id)` |
| Its screen was unplugged | `stage.screen_lost(id, name)` |
| Who is on which display | `stage.set_assignments(vec![(Beamer1, ids), (Beamer2, ids)])`; players without a microphone may be in it |
| Who sings, which voice | `stage.set_singers(duet_voices::singers(…))` |
| Single-screen mode, look, songbook | `set_single_screen`, `set_settings(app.screen_settings())`, `set_songbook` |
| The settings' difficulty, for players who have none of their own | `show.set_difficulty`: the desk shows it, the stage judges by it |
| Loading starts / the media are ready | `stage.unload()` / `stage.load(song, player)`, then `set_singers` |
| The buttons | `home`, `get_ready`, `play`, `pause`, `resume`, `stop`, `skip_forward`, `skip_to_lyrics`, `skip_to(sec)`, `set_lyrics_hiding`, `set_speed_round`, `set_speed`. The skips are true if it went somewhere: only ahead, only in a song. `home`, `get_ready` and `play` are slow after a song whose file has to be loaded again |
| The player says its file ended, or it broke off | `stage.ended()` |
| First video frame, video gone | `stage.set_has_video` |

What is allowed when is `uk-core`'s `PlaybackState::can_…` with the view's `any_display_open`; a call that is not allowed does
nothing. For elapsed and remaining time `StageView::position` has a moment, the song's place at it and its timeline: between two
views the page goes on by itself with `speed` while `running`.

`send` gets `uk-core`'s `GameMessage`s for `packages/game-view`, about 60 a second. It is called under the stage's lock: put
them into the display's Tauri channel and return. Times in them are on the clock of `core_now_sec()`.

`player` is a [`ports::SongPlayer`](src/ports.rs), `speakers` a `ports::Speakers`: both are for `uk-media` to fill.

## The songbook

[`PartyHost`](src/songbook/host.rs) is what the app implements over its library, its queue and the stage; every method says
what it has to answer. Then, once per app:

| When | Call |
|---|---|
| The app starts | `SongbookService::new(host, settings, sidecars, languages_folder, previews_folder, on_news)`, then `auto_start()`: it starts only if the DJ has chosen that, so on a new install nothing does |
| Songs came, went or changed; a source was connected or lost | `library_changed()` |
| A mark was set or removed; a song failed to load or works again | `marks_changed()` |
| `SongbookNews::Changed` | Read `songbook().status()` for the panel and give `code()` to `stage.set_songbook` |
| `NewRequest(Notice)`, `LinkLost(Notice)` | Show it |
| The app closes | `stop()`, and wait for it: otherwise the public link's program may outlive the app |

`run` gets only commands that the moment allows (`songbook/dj.rs` has checked them), already in range.

`previews_folder` is for the phones' clips (up to 200 MB, the longest unused go first); it belongs to the cache. `youtube()` is the resolver of
the stage: a video that was looked up for a song costs a phone nothing. Phones cause at most about 40 lookups an hour, and
never while a song is loading for the stage.

## History and ratings

| When | Call |
|---|---|
| The app starts | `History::open(store)`, `Ratings::open(store)`; `PartyHost` gives both to the songbook |
| `Event::Sung` | `ratings.song_sung(song, finished)`, `history.record(performance, stage)`; the latter may bring a notice |
| `StageChanged` | `ratings.stage_changed(state)` |
| The songs changed | `ratings.library_changed(songs)` |
| A phone has rated (`PartyHost::rated`) | The library reads the stars again |

## The log, and when something goes wrong

`uk_app::diagnostics` has all of it. It replaces the app's own `log_file.rs`; the files keep their names.

| When | Call |
|---|---|
| First, once the folders are known | `AppLog::new(&paths.logs).start()`, then a line with the version and the system |
| Right after | `log_faults(\|what\| …)`: a panic on any thread is in the log, with the way there. `what` is for a "Something went wrong" in the window; it is called on the thread that failed, so only pass it on |
| The app runs | `watch_memory()`: a line every 30 s |
| The window is there | `HangWatch::start("The window", …)`: `ask` posts `watch.answered()` to the main thread. A second one for the page: `ask` sends it an event, its command calls `answered()` |
| Settings: "Today's log", "Log folder" | `newest_log(&paths.logs)`, to open or to choose in its folder |
| Settings, on macOS | `crash_report_folder()` and `crash_reports(&folder, "<the program's file name>")`, the newest first; nothing is shown when there are none |

**Where and how much.** `logs/app-2026-12-17.log` in the app's data folder; a file that reaches 10 MB is followed by `…_001.log`.
The last seven files stay, so at most 70 MB. Our crates log from `Debug` on, other libraries from `Warn` on.

**What is never in it.** Nothing of ours logs a password, a PIN or a phone's id. What other programs say is masked as well:
values after `pin`, `pass`, `password`, `token`, `sig`, cookies and authorization headers, and YouTube's signed addresses, which
name this computer's address on the internet. **What is in it:** folders with their full names (so the name of the computer's
user), songs, devices, and the songbook's public link, which is another one at every start.

## The editor

The agreement is [`packages/editor/src/audio.ts`](../../packages/editor/src/audio.ts); `core-audio.ts` next to it calls these
commands. The types are in [`messages.rs`](src/editor_audio/messages.rs).

| Command | Calls `show.editor` | |
|---|---|---|
| `editor_listen(channel)` | `listen(move \|m\| channel.send(m))` | A `Channel<EditorMessage>` |
| `editor_open(addresses)`, `editor_close()` | `open`, `close` | Slow |
| `editor_send(command)` | `send` | **A plain `fn`, not `async`:** the order counts. Returns at once |
| `editor_peaks(source)`, `editor_pitch_line(source)`, `editor_vocal_trace(source)` | `peaks`, `pitch_line`, `vocal_trace` | Slow. `tauri::ipc::Response::new(bytes)` |
| `editor_reload(source, address \| null)` | `reload` | Slow |
| `editor_microphones()` | `microphones` | |
| `editor_open_microphone(id, gain)`, `editor_close_microphone()` | `open_microphone`, `close_microphone` | Slow |
| `editor_set_gain(gain)` | `set_gain` | |
| `editor_record(passage, leadInMs, speed)` | `record` | As long as the passage and its lead-in, divided by the speed. A `Response` with a WAV file, empty if it was thrown away |
| `editor_stop_recording(keep)` | `stop_recording` | |
| `editor_play_take(play)` | `play_take` | Slow: `true` answers when the take was heard or stopped |
| `core_now_ms()` | `uk_app::core_now_ms()` | A plain `fn`: the page measures how long it takes |

It plays on the game's output. A song on stage and the editor do not know of each other: leave the editor before a party.

## Texts

New keys for `languages/*.json` (the English ones are in the code until then):

| Key | English |
|---|---|
| `recorder.busy` | Not while a passage is being recorded |
| `recorder.no_microphone` | Choose a microphone first |
| `mic.shared` | Shared with other programs through {0} |
| `mic.in_use` | In use by {0} |
| `mic.in_use_unknown` | In use by another program |
| `mic.refused` | Cannot be opened |
| `mic.taken` | Microphone taken |
| `mic.taken_detail` | {0}: {1}. Close that program; the mic connects by itself. |
| `recorder.gaps` | The recording has gaps: the computer was too busy. Sing it once more. |
