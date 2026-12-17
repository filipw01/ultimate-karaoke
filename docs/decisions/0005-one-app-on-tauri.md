# 0005: One app on Tauri, after the Phase 0 spikes

> **Status:** Accepted (owner, 2026-12-17) · **Date:** 2026-12-17

## Context

The [plan](../plan.md) joins the Creator Tool and Ultrastar DJ into one app: Tauri 2, SolidJS 2, a Rust core, and
the Python engine as it is. Phase 0 had to prove the hard parts before anything depended on them: video under a
transparent web view, two sound devices at once, microphones, the editor's own mixer, the web view itself, and
running the engine from Rust. The plan's gate asks for a pass on Windows, macOS, Fedora and Ubuntu.

All six spikes pass on the owner's machine (Fedora 45, KDE, Wayland). The numbers are in the
[plan](../plan.md#results-of-the-spikes-2026-12-17) and in each spike's `RESULT.md`. What is missing:

- **Windows and macOS were not run.** No such machine is available to the agents. For the video layer there is
  a researched proposal, not a measurement. Ubuntu was run only in a container (GNOME Shell 50, headless): the
  video layer works there.
- **Nobody has looked or listened.** Every number comes from counters, captures and recordings on a nested screen
  or virtual sound outputs. The owner's checks take about half an hour in total.
- **YouTube depends on a current yt-dlp.** With the system's version (2026.10.21) a video was cut off after
  60–76 seconds; with 2026.12.06 a 213 s song played to its end in three windows. Which of the two caused the
  limit is not known, so it can come back.
- **The engine baseline** (record, replay, three live runs) is built and reported separately.

## Decision

**Go on Linux.** The app is built as planned, Linux first, with the layers and libraries the spikes chose.

**Windows and macOS stay open.** The owner has both and tests them once everything works on Linux, before any
work that exists only for them. What to build and run there first, in four steps, and which result means go, fallback or no-go, is
written in [uk-video-layer's README](../../crates/uk-video-layer/README.md#what-to-build-and-run-first). Three
outcomes are prepared:

- the proposed native layer works: nothing changes;
- it does not, but frames drawn in the page do: that system ships with the page layer (it works on Linux at about
  twice the processor time, with the 720p cap);
- neither works on a system: that system keeps the Avalonia app, and the plan's no-go row applies to it alone.

## Alternatives considered

- **Wait for all four systems before building anything**: the owner's system is the one where both old apps had
  web view trouble, and it passes. The engine work, the chart and editor packages, the Rust port of DJ's core and
  the library do not depend on the video layer. Waiting would stop work that every outcome needs.
- **Plan B now (Avalonia stays the host and gets a Creator mode)**: nothing measured argues for it. It stays the
  fallback for a system where the layer fails.
- **Draw the game natively as well**: the canvas held 60 frames a second over playing 1080p video on the weak
  integrated GPU, so the reason for it is gone on Linux.

## Since then (2026-12-17)

The app on Linux now plays a local song and a whole YouTube song (213 s) from load to scores with two displays in
an invisible session: every picture shown in three windows, 60 frames a second on the displays. The crates and the
app pass a type check for Windows and macOS; nothing was linked or run there.

## Consequences

- Windows and macOS are a known gap until they are run. The video layer and the device code sit behind small
  interfaces, so a system can get its own implementation or the fallback without touching the rest.
- The app has to keep its own yt-dlp current, as both old apps do.
- `pipewire` instead of `pulse` for mpv's sound has to be confirmed on a real sound card.
- The owner's checks by eye and ear decide whether "pass by numbers" is a pass.
