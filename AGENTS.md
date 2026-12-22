# Agent Guide

Rules for everyone (people and AI agents) working in this repository. Read [docs/plan.md](docs/plan.md) first: it
says what is built, in which order, and why.

## Sources (read-only)

| What | Where | Use |
|---|---|---|
| Ultrastar Creator Tool | `/var/home/filip/Projekty/UltrastarCreatorTool` | Already merged in as `creator/` with its history. Work in `creator/`, never in the original |
| Ultrastar DJ (C#, Avalonia) | `/var/home/filip/Projekty/Ultrastar-DJ` | The specification for the Rust port: its `docs/00`–`06` and its tests. Where docs and code disagree, the code and its tests win |
| The owner's songs | `/var/home/filip/Muzyka/karaoke songs` | Test input. Read only |

Never change, move or delete anything in these three places. The DJ checkout has uncommitted work of someone else.

## Several agents work here at the same time

One checkout, no branches, so:

- **Stay in the folders your task names.** Need a change elsewhere? Say so in your report instead of making it.
- **Commit only your own paths**, in small steps: `git add <your paths>` then
  `git commit -m "<message>" -- <your paths>`. Never `git add -A`, `git commit -a`, `git stash`, `git reset`,
  `git checkout <path>`, `git clean` or a rebase: they touch other agents' work. If `index.lock` exists, wait a
  moment and try again.
- **Work in the checkout, never on a copy you copy back.** On 2026-12-17 a tree copied over the checkout
  overwrote other agents' uncommitted edits, and they were lost. If you must build elsewhere (a clean copy of
  HEAD under `local/`), nothing flows back by copying: make the change again in the checkout, file by file, in
  your own paths. A change in someone else's folder is made by its owner.
- **Commit often**, so little can be lost and HEAD stays buildable. A change that breaks another folder is
  announced before it is committed, and the other side commits right after.
- Conventional commit messages (`feat(core): …`, `test(engine): …`, `docs(plan): …`).
- **`origin` is the owner's private GitHub repository** (`filipw01/ultimate-karaoke`, since 2026-12-22). Only the
  overseeing thread pushes: `main`, never forced. Workers commit locally as before. No other remote, no pull
  request, issue or release, and nobody changes who can see the repository.
- Never commit audio, video, session data, models or evaluation songs. Local-only files go in a `local/` folder
  (ignored by git).
- Each spike is its own project with its own `target/` or `node_modules/` (a Rust spike's `Cargo.toml` has an
  empty `[workspace]` table), so builds do not wait for each other. `crates/` is one Cargo workspace.

## This machine

Bazzite (Fedora 45, immutable), Wayland (KDE), 16 cores, 30 GB RAM.

- Present: Rust 1.100, Node 26 + npm, system Python 3.15, gcc, ffmpeg, yt-dlp, `distrobox`, `podman`; development
  files for `webkit2gtk-4.1` and `gtk+-3.0`.
- Present at runtime only, **no headers and no pkg-config**: `/usr/lib64/libmpv.so.2`, `/usr/lib64/libportaudio.so.2`.
  Load them at runtime (`libloading`) with hand-written declarations of the functions used, as Ultrastar DJ does
  with P/Invoke. No `clang`, so no `bindgen`. No ALSA or PipeWire development files, so crates that link them at
  build time (for example `cpal`) do not build here.
- Do not install system packages (`rpm-ostree`, `dnf`). If something cannot be done without one, report it.
- Python 3.12 is not installed. The Creator Tool's old virtual environment
  (`/var/home/filip/Projekty/UltrastarCreatorTool/.venv`, with torch, WhisperX, Demucs and onnxruntime) points to an
  interpreter that no longer exists (`/tmp/uct-python/…`). Do not repair it in place.
- **Memory is the limit: every heavy job goes through `tools/heavy.sh`.** The machine has run out of memory three
  times: twice on 2026-12-16 (the kernel killed a model run and bb restarted), and on 2026-12-17 it froze so that
  the owner had to switch it off, which interrupted every agent and cost uncommitted work. A heavy job is
  anything that may use more than about 2 GB or all cores, or runs longer than ten minutes: a `cargo` build or
  test run, an `npm install` or a bundler build, browser tests, a model run, `check-head.sh`, a soak run.
  - `tools/heavy.sh <command>` takes the shared lock (one heavy job at a time, for all agents together), waits
    until the machine has room, and runs the command at low priority inside a memory limit (6 GB unless
    `HEAVY_MEM` says otherwise; a model run: `HEAVY_MEM=11G`). A job that grows past its limit is ended alone.
    For `cargo` add `-j 6`. It needs systemd, so run it outside the command sandbox.
  - Never start such a job without it, also not "just this once" and not while waiting for the lock. If it
    answers "no room" (exit code 75), do light work and try later; do not work around it.
  - A long job that is light (under 2 GB and one core) may skip the lock with `HEAVY_NO_LOCK=1`, never the limit.
  - Start heavy jobs in the background and do something light meanwhile. Do not leave a dev server, a watcher,
    a browser or an engine running when you are not using it. Commit before a heavy job starts.
- **Sound in a check goes through `tools/own-sound.sh <command>`**, a sound server of its own. Never make a sink or a
  source on the owner's sound server, never change its default output, its volume or where a program plays. On
  2026-12-17 the checks' silent outputs moved the owner's running app 18 times in a quarter of an hour and were saved
  as its choice, and a recorder that followed the default wrote silence. A test that truly needs the owner's real
  speaker or microphone says so in its name, is run by no script, and only with the owner's word.
- The owner uses this computer while you work. A program that opens a window or plays sound must close by itself
  after a short time, stay quiet (low volume, a few seconds), never go fullscreen and never take the microphone for
  longer than a test needs.

## Code rules

- **No media in the web view**: no `<audio>`, `<video>`, WebAudio, `getUserMedia`, `MediaRecorder` or iframe for
  anything the user hears, sings into or is scored on, and no `setTimeout` or animation frame as a time source. The
  Rust core plays, records and keeps time; the web view draws.
- **The engine (`creator/backend/`) is not rewritten.** Changes are additions: new functions in
  `creator/backend/services/` with unit tests, new endpoints next to the old ones, new parameters whose default
  behaves as before. No model, version or default changes. `creator/AGENTS.md` applies inside `creator/`.
- **Port behaviour with its tests.** For code ported from Ultrastar DJ, port the tests first, then the code that
  makes them pass. Units in names (`gap_ms`, `video_gap_sec`). Nothing in an audio callback allocates, locks or
  logs.
- Dependency rule for `crates/`: `uk-core` depends on no other crate of ours and does no I/O; the other crates
  depend on `uk-core` only (`uk-usdb` and `uk-songbook` also on `uk-store`, for their settings documents, as in
  DJ's `Infrastructure`); `uk-http` depends on none of ours, and every crate that speaks to a server uses it
  (it is the only place an HTTPS client is made); only the app wires them together. The app is two parts: `crates/uk-app` (orchestration
  without Tauri, so it can be tested without a window; it may depend on every `uk-*` crate) and
  `apps/desktop/src-tauri` (windows, commands and events around it).
- **Two languages: English and Polish.** Every text the user sees goes through a key and exists in both; no
  other language files are kept (owner, 2026-12-17).
- Few dependencies in the interface; exact versions pinned. Solid 2.0 is new: check a library supports it before
  adding it.
- Tests for new behaviour, and they pass before you report. Say plainly what you could not test (other operating
  systems, hardware you do not have, anything that needs eyes or ears).

## Reporting

- A spike ends with `spikes/<name>/RESULT.md`: the question, what was built, how to run it, the numbers measured,
  pass or fail for each criterion of the plan, what the owner has to check by eye or ear (exact steps), and what
  is untested (Windows, macOS, hardware).
- Other work ends with a short report: what exists now, how it was verified, what is open, what you need from
  another workstream.
- Do not edit `docs/plan.md`; the overseeing thread keeps it. Propose changes in your report.
