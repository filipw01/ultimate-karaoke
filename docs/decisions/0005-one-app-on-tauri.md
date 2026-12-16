# 0005: One app on Tauri, after the Phase 0 spikes

> **Status:** Proposed (waits for the owner) · **Date:** 2026-12-17

## Context

The [plan](../plan.md) joins the Creator Tool and Ultrastar DJ into one app: Tauri 2, SolidJS 2, a Rust core, and
the Python engine as it is. Phase 0 had to prove the hard parts before anything depended on them: video under a
transparent web view, two sound devices at once, microphones, the editor's own mixer, the web view itself, and
running the engine from Rust. The plan's gate asks for a pass on Windows, macOS, Fedora and Ubuntu.

All six spikes pass on the owner's machine (Fedora 45, KDE, Wayland). The numbers are in the
[plan](../plan.md#results-of-the-spikes-2026-12-17) and in each spike's `RESULT.md`. What is missing:

- **Windows, macOS and Ubuntu were not run.** No such machine is available to the agents. For the video layer on
  Windows and macOS there is a researched proposal, not a measurement.
- **Nobody has looked or listened.** Every number comes from counters, captures and recordings on a nested screen
  or virtual sound outputs. The owner's checks take about half an hour in total.
- **YouTube played for the first minute of a video only.** The system's yt-dlp gets addresses YouTube cuts off
  after 60–76 seconds. A test with a current yt-dlp is running.
- **The engine baseline** (record, replay, three live runs) is built and reported separately.

## Decision

**Go on Linux.** The app is built as planned, Linux first, with the layers and libraries the spikes chose.

**Windows and macOS stay open.** They are tested as soon as a machine is available, before any work that exists
only for them. Three outcomes are prepared:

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

## Consequences

- Windows and macOS are a known gap until they are run. The video layer and the device code sit behind small
  interfaces, so a system can get its own implementation or the fallback without touching the rest.
- The media core's first task is a YouTube video played to its end.
- `pipewire` instead of `pulse` for mpv's sound has to be confirmed on a real sound card.
- The owner's checks by eye and ear decide whether "pass by numbers" is a pass.
