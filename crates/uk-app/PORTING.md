# Porting `UltrastarDJ.App/Services` to `uk-app`

> **Status:** Current · **Last updated:** 2026-12-17

The half of DJ's services that has no window: what connects microphones, outputs, the song and the score. The rules of the port
are those of [`uk-core`](../uk-core/PORTING.md). How the app uses it: [README.md](README.md).

| C# (`UltrastarDJ.App`) | Rust (`src/`) |
|---|---|
| `Services/OutputsService.cs` | `outputs.rs` (the rules), `desk.rs` (saving, what follows from a change) |
| `Services/PlayersService.cs`, `AudioInputService.cs`, `SyncTestService.cs` | `desk.rs` |
| `Services/DjMicService.cs` | `desk/dj_mic.rs` |
| The logic of `ViewModels/PlayersPanelViewModel.cs` and `DjMicViewModel.cs` | `desk.rs`, `desk/view.rs` |
| `Services/PlaybackService.cs` from Play to the scores | `stage.rs`, over `uk-core`'s `GameScreens` |
| `PlaybackService`: loading, pictures, error texts | Not here: `uk-media` and the app |
| `Services/SongbookService.cs`: what guests and the DJ's phone see and may do | `songbook/`; the server, its settings, requests and texts are in [`uk-songbook`](../uk-songbook/PORTING.md) |
| `Services/PhonePreviewService.cs` | `songbook/phone_sounds.rs`: what a phone hears of a song, previews and whole songs, and when YouTube may be asked |
| `Services/SingingHistoryService.cs` | `history.rs`, with the shapes of `packages/dj-panels/src/sessions-host.ts` |
| `Services/SongRatingsService.cs` | `ratings.rs` |
| `App.axaml.cs` (Serilog, `CatchUnexpectedErrors`), `Diagnostics/MemoryLog.cs`, `UiHangLog.cs`; the files of `ViewModels/SettingsPanelViewModel.cs` | `diagnostics/` |
| – | `rehearsal.rs`: singing from files; `editor_audio/`: the editor's sound |

What a round is (hiding lyrics, speed round, skipping ahead, difficulty per player), the history, the ratings and the phones
are as in DJ's branch at `ff2053f`: a provisional decision, see [the port's status](../../docs/port-status.md).

DJ has no tests for its app project, so all tests here are new (`tests/app/`). They run against `room.rs`, a backend without
devices that runs in real time and whose microphones hear its speakers. The songbook's (`tests/songbook/`) ask its server over
real HTTP, with a party made up for them.

## Different on purpose

| What | C# | Here | Why |
|---|---|---|---|
| Who tells whom | Events on the UI thread, in which services call each other | The desk and the stage only report; `show.rs` passes on what concerns the other | No UI thread; neither can wait for the other's lock while it holds its own |
| Linux speakers | `pulse/…` | `pipewire/…`; the same speaker's old settings, latencies and calibrations count | Another output of libmpv is used |
| Microphone names | With ALSA's card number | Without; old names are renamed when loading | The number changes with every restart |
| A microphone that drops out and comes back (`0a3a20b`) | The service opens it again when its poll sees it | `uk-audio`'s engine does, once a second; the desk only tells it | It owns the streams |
| The microphones of a song | Opened for whoever sings | Also refused to tests and calibration until the song is over | Two users of one stream |
| Master volume of the DJ's microphone, meters | Polled by each view | One event with all open microphones, 20 a second | The page is another process |
| A song that was sung | The history and the ratings listen to the playback state | `Event::Sung` brings the song and its scores; the app gives it to both | They need nothing of the stage, and can be tested alone |
| Files a phone hears a preview of | Any the song names | Only those really inside the source's folder, as for whole songs | A song's text must not choose a file elsewhere |
| Secrets in the log | Not written by DJ itself | Also masked in what other programs say (`secrets.rs`) | ffmpeg, mpv and yt-dlp print YouTube's signed addresses, with this computer's address in them |
| The memory's line | The process and .NET's heap | The app, its pages, and the programs it started | The pages and the engine are programs of their own |
| A freeze | Also told after the computer slept | Not then | Nothing was frozen |
| Other libraries in the log | Everything | From `Warn` on | They would fill it |
| Play while calibrating | Possible | The song takes the microphones; the calibration fails | – |

## The editor's recorder

A take is placed by two measured things: the mixer says when a moment of the song is at the output's converter, the recorder when
a sample was at the microphone's. What is left, the speaker's and the microphone's own delay, comes from the player's
calibration with the same microphone: its total, minus the output's buffer (two blocks of 512) and the pitch analysis
(`RECOGNITION_MS`, measured by a test), minus the driver's input delay. Without a calibration it is DJ's estimate.
