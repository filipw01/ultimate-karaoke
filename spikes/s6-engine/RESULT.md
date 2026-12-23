# S6: can the app run the unchanged engine from Rust?

**Answer: yes on this machine (Fedora, systemd).** The engine starts in 0.4 s, a second start attaches to it, a song went
from the queue to its chart, and the priority can be lowered and raised again. Nothing in `creator/` was changed. Windows
and macOS need their own code for priority and stopping, and neither was tried.

| Criterion | Verdict | Measured |
|---|---|---|
| Queue a song from the spike and get its chart (plan) | **Pass** | A 125 s song: chart after 88 s, 216 notes |
| A second start attaches instead of starting again (plan) | **Pass** | Same process, 0.00 s; eight starts at once give one engine |
| Wait for `/api/health`, read the version (task) | **Pass** | Ready after 0.31–0.41 s |
| Lower and restore the priority (task) | **Pass on Linux with systemd** | Share of a contested core: 50 % → 0 % → 49 % |
| Output into a log (task) | **Pass** | `<data folder>/engine.log`, also after the app is gone |
| Stop cleanly (task) | **Pass** | 0.20 s when idle, 0.15 s and 0.25 s in the middle of a separation |

## What was built

A small supervisor ([src/lib.rs](src/lib.rs)) with a command line around it ([src/main.rs](src/main.rs)), and eleven tests
against a stand-in engine ([tests/](tests/)).

- `ensure` takes a file lock in the data folder, reads `engine.json` (process id, its start time, port, app version), and
  attaches if that process lives and answers. Otherwise it starts one. The start time protects against a reused process id.
- If the wanted port is taken by something else, that program is left alone and a free port is used. **Port 8001 is refused.**
- An engine started by another app version is reported, not replaced silently.
- The engine writes straight into the log file, not through a pipe, so it neither blocks nor fails when the app ends. Over 5 MB the old log becomes `engine.log.1`.
- `stop` sends SIGTERM, waits, then ends the engine and its helpers by force.
- With systemd, the engine runs in a scope of its own, with a memory limit (7 GB here).

## How to run

```sh
cd spikes/s6-engine
lock="flock ../../local/locks/heavy.lock nice -n 10"
$lock ./run.sh "<song.mp3>" en               # tests, then everything in the table; about 2 minutes
$lock ./run.sh "<song.mp3>" en interrupt     # tests, then a stop in the middle of a separation
target/release/s6-engine status              # also: ensure, background, normal, stop
```

It uses port 8016 and its own data folder `local/data` (`S6_DATA`, `S6_MEMORY` change that), and the Python environment
from [local/engine](../../local/engine/README.md). The song is only read; the engine gets a copy.

## The run with the real engine

Bill Withers – Ain't No Sunshine, 125 s:

| Time | |
|---|---|
| 0.41 s | Engine ready on port 8016; the app then ended without stopping it |
| +0.00 s | Second start: attached to the same process |
| | Start with another app version: reported |
| 0 → 29 s | Separating; background priority set at 2 s and taken back at 12 s |
| 29 → 31 s | Lyrics |
| 31 → 88 s | Generating, then ready; the chart was fetched: 216 notes, `#TAGS:Draft` |
| | Stopped by itself in 0.20 s; afterwards no engine is running |

Memory at most 4.7 GB. The slowest answer to `/api/health` was **1.15 s**, while the models ran.

**Stopped in the middle of a separation**: the engine ended by itself in 0.15 s, nothing was left running, and at the
next start it took up the same song again without being asked (seen in the log, twice). The separation starts from its
beginning. I stopped the engine again there, so a resumed song was not followed to its chart.

## What we learned

**Priority: not `nice`, but a systemd scope.** A normal user may lower a process with `nice` but not raise it again (tried:
permission denied). The scope's `CPUWeight` goes both ways. In the test the stand-in engine
shares one core with a busy rival of equal weight: it gets 50 % normally, 0 % with `CPUWeight=idle`, 49 % after `CPUWeight=100`.
KDE already gives some apps' scopes a hundred times the normal weight (seen here: 10000 for bb, Zoom and Telegram against
100), so the engine in its own scope gives way to such an app even before it is lowered. Whether our app gets that weight depends on the desktop, so
the app should still lower the engine while someone sings.

**A scope also protects the app.** Without one, the engine belongs to the app's own group. If the system runs out of memory
and ends the engine, systemd then ends the whole group, and the app with it. A scope with its own limit keeps the damage
to the engine.

**What the priority does not cover:** the graphics card and memory. Whether a separation on the graphics card disturbs the
game view was not measured.

**A scope needs a new name for every start.** systemd keeps the old one for a moment; a restart right after a stop failed
because of that. Fixed, with a test.

## Not tested

- **Windows**: `SetPriorityClass`, a job object to end the helpers, and some way to ask for a clean end (there is no SIGTERM). **macOS**: background policy, process groups.
- Linux without systemd: the engine runs and stops, but `set_background` answers "not possible". Tested only as far as that answer.
- The packaged engine. From reading the code: it ends itself when its parent ends, so there a crashed app leaves nothing to attach to.
- An engine on the graphics card, a long queue, several days of running, sleep and wake-up.
- The quality of the chart. That belongs to the engine's own evaluations.

Nothing here needs the owner's eyes or ears.

## Proposals

1. **`/api/health` should also give `pid` and `data_dir`** (an addition in `creator/backend`). Then the app can recognise an
   engine that somebody started by hand, and refuse two engines on one data folder. Today it knows only those it started. An engine started by hand
   on port 8001 may use the same data folder, and the supervisor cannot see that.
2. While someone sings, use the queue's pause **and** the low priority: the pause stops the next song, the priority covers the one in work.
3. The app waits at least 3 s for an answer, and treats the engine as dead only when its process is gone, not after one late answer.
4. Move `src/lib.rs` into the app's crate for the engine once the phase for it starts. The tests go with it.
