# Phones as microphones: can a phone's browser be a singer's microphone?

**Answer: yes on this computer, not yet proven on a phone.** Up to eight browsers sent their microphone through an invented
Wi-Fi, and the voice came out where it was sung. **No real phone was tried**, neither iPhone nor Android, and no real Wi-Fi.
The weakest point is the iPhone: by the reports, Safari refuses a WebSocket behind a certificate that was accepted by hand.
The spike therefore has a second way (short requests) that passes the same measurements. Whether Safari allows
the microphone on such a page at all was read in its source code, not seen.

| Criterion | Verdict | Measured, 5 minutes each |
|---|---|---|
| Within 20 ms of the truth for 99 % of the blocks, ordinary Wi-Fi | **Pass** | 100 % for four and for eight browsers; 99 % of the blocks within 1.5 ms |
| No drift over five minutes | **Pass** | At most 0.8 ms between the first and the last 30 s |
| A lost block never moves the rest | **Pass** | 2 % lost in the simulator: the same numbers as without loss; 1 % lost and 2 s of no Wi-Fi in browsers: all of what arrived within 8.1 ms |
| The pitch the same as read directly | **Pass**, but not to the last reading | The same note in 99.6 to 99.9 % of the readings, 99 % of them within 2.6 cents. The rest is mostly beside holes. On bad Wi-Fi 93 % |
| Under 5 % of one core for four phones | **Pass**, with little room | 4.2 % (WebSocket), 4.6 % (POST); 3.5 % of it is the analysis any microphone needs |
| Under 10 % of one core for eight | **Pass**, with little room | 8.2 % (WebSocket), 8.9 % (POST); 7.0 % of it is the analysis |
| iPhone and Android both work | **Open** | Needs real phones: [steps below](#what-the-owner-must-check-by-hand) |

"Truth" in the browser runs is where most of the song lies on the tape. So these runs show jitter and drift, not a constant
delay. A phone's own input delay is such a constant, and only a real phone shows it.

## What was built

A Cargo workspace of its own. It uses `uk-audio` as it is (`AudioBackend`, `MicEngine`) and changes nothing in the app.

- **The page** ([page/](page/)): one button. It takes blocks of 20 ms, 16 bit, stamps each with its sample count and the
  phone's clock, and sends them from a Worker. WebSocket first; if that is refused, POST requests, one after the other.
- **The server** ([src/server.rs](src/server.rs)): HTTPS with a certificate it makes itself ([src/certificate.rs](src/certificate.rs)).
- **The placer** ([src/placer.rs](src/placer.rs)): puts every sample where it was sung. When a block *arrives* is not used.
  Three clocks are related: the phone's sample count, the phone's clock (stamps) and the computer's (questions and answers).
- **`PhoneBackend`** ([src/backend.rs](src/backend.rs)): an `AudioBackend`. Every phone is a device; the app's own engine opens it.
- **The lab** ([src/lab.rs](src/lab.rs)): real Chromium browsers with a song made in code as their microphone, an invented Wi-Fi
  between ([src/wifi.rs](src/wifi.rs)), and a judge that looks for every 20 ms of the song on the tape.

**Everything is handed on 150 ms late**, always the same. That is the time a block has to arrive. The scoring can subtract it.
The singer sees their note that much later, and **a phone's voice cannot be played over the speakers live**.

## How to run

From the root of the repository:

```sh
tools/heavy.sh spikes/phone-mic/check.sh                       # format, clippy, build, 13 tests, the simulator
HEAVY_MEM=10G tools/heavy.sh tools/own-sound.sh spikes/phone-mic/measure.sh \
  "--phones 4" "--phones 4 --mic worklet --way post" "--phones 4 --wifi bad --pause 120,2 --lose 0.01" \
  "--phones 8" "--phones 8 --mic worklet --way post"           # the table below, 6 minutes, 28 browsers at once
HEAVY_NO_LOCK=1 HEAVY_MEM=2G tools/heavy.sh tools/own-sound.sh \
  node spikes/phone-mic/page-check.mjs [--refuse-socket] [--worklet]   # the page: start, hide, come back
```

It serves on 127.0.0.1 only, unless another `--address` is given.

## The numbers

### Browsers

Chromium 140 headless, five minutes, all 28 browsers at the same time and at low priority: harder than eight phones, because
here one computer also does the phones' work. "Direct" is Chrome's own way to the samples, "WebAudio" the one every browser has.
Worst phone of each run:

| | off 99 % | worst | within 20 ms | drift | silent | same note | CPU: net and placing + analysis | memory | network |
|---|---|---|---|---|---|---|---|---|---|
| 4, direct, WebSocket | 1.25 ms | 1.33 ms | 100 % | 0.40 ms | 0.14 % | 99.80 % | 0.68 + 3.50 % | 42 MB | 3.0 Mbit/s |
| 4, WebAudio, POST (**as expected of iPhones**) | 0.81 | 1.31 | 100 % | 0.52 | 1.10 % | 99.61 % | 1.06 + 3.51 % | 42 MB | 3.9 |
| 4, direct, **bad** Wi-Fi, 1 % lost, 2 s of nothing | 7.42 | 8.08 | 100 % | 2.29 | 11.26 % | 93.22 % | 0.61 + 3.51 % | 42 MB | 3.0 |
| 8, direct, WebSocket | 1.25 | 4.19 | 100 % | 0.58 | 0.21 % | 99.74 % | 1.21 + 7.01 % | 57 MB | 6.0 |
| 8, WebAudio, POST | 1.46 | 1.60 | 100 % | 0.79 | 1.16 % | 99.67 % | 1.88 + 7.01 % | 58 MB | 7.8 |

- CPU is the share of one core. The analysis costs the same for any microphone; only the first number is new.
- "The rest is mostly beside holes" is an inference: more silence goes with fewer equal notes. It was not checked one by one.
- "Silent" are blocks that came too late or never. Late blocks leave a hole; they move nothing.
- Memory is of the server and the placers, without the browsers.

### Simulator

20 songs of five minutes each, against the exact truth. Off: ms from where it was sung.

| | off 50 % | off 99 % | worst | drift | silent |
|---|---|---|---|---|---|
| No trouble | 0.31 | 0.33 | 1.36 | 0.01 | 0 % |
| Ordinary Wi-Fi | 0.34 | 0.95 | 6.98 | -0.57 | 0.10 % |
| Converter 200 ppm too fast | 0.43 | 1.13 | 7.48 | 0.84 | 0.10 % |
| Converter 200 ppm too slow, phone clock 50 ppm fast | 0.40 | 1.17 | 6.46 | 0.78 | 0.11 % |
| 2 % of the blocks lost | 0.34 | 0.95 | 6.98 | -0.57 | 2.08 % |
| No Wi-Fi for 2 s | 0.34 | 0.98 | 6.98 | -0.57 | 0.72 % |
| The phone stands still for 5 s | 0.35 | 0.99 | 6.98 | 0.57 | 1.82 % |
| Bad Wi-Fi | 1.42 | 4.98 | 9.97 | -4.92 | 8.30 % |
| Bad Wi-Fi, 300 ms to wait | 1.42 | 4.99 | 9.97 | -4.96 | 1.66 % |

How long a block needs to the computer, ms, and the share that is too late for a wait of:

| | 50 % | 99 % | 99.9 % | worst | 60 ms | 100 ms | 150 ms | 200 ms | 300 ms |
|---|---|---|---|---|---|---|---|---|---|
| Ordinary | 5.9 | 72 | 146 | 196 | 3.2 % | 0.66 % | 0.19 % | 0 | 0 |
| Bad | 26 | 322 | 382 | 426 | 35 % | 18 % | 9.7 % | 6.5 % | 2.2 % |

What "ordinary" and "bad" mean is invented (`src/wifi.rs`). It is not a measurement of anybody's Wi-Fi.

### What went wrong on the way

Browsers do not simply hand over a microphone. Each of these shifted the sound by 10 to 130 ms before it was mended:

- **Chrome changes its sound output after 30 s of exact silence**, and the count jumps. The page now writes something 120 dB down.
- **WebAudio's store before the page runs dry**: it puts in zeros, and everything after is late for good. The page counts them out.
- **WebAudio's thread stands still for a moment**: the store fills up, and the sound in it is late by an unknown time. In an
  earlier run this put one phone of eight 32 ms off for a third of the song. Forced every 15 s, it left 26 and 52 % within
  20 ms. The page now notices it by the clock and begins with an empty store: 98 % and more, wrong for about 0.6 s each time.
- Chrome's direct way avoids WebAudio and all three. No other browser has it for sound.

The table is the last code, one run. In the run before it, without the third correction, 27 of 28 browsers passed.

## What the browsers allow

Read on 2026-12-28; **nothing here was tried on a phone**. "Source" is the browser's source code.

| On a page with a certificate accepted by hand | iPhone Safari | Android Chrome | Firefox Android | Samsung Internet |
|---|---|---|---|---|
| Microphone | Expected: source ties it to `https`, not to the certificate. One project's notes say no | Expected | Expected | [From 6.2](https://caniuse.com/mdn-api_mediadevices_getusermedia); certificate: nothing found |
| AudioWorklet | Yes | Yes, and the direct way | Yes | [From 9.2](https://caniuse.com/mdn-api_audioworklet) |
| WebSocket | **Expect no** | Likely | Unknown | Unknown |
| POST | Expected | Expected | Expected | Expected |
| Screen stays on | [From iOS 16.4](https://caniuse.com/wake-lock) | Yes | Yes | [From 14](https://caniuse.com/wake-lock) |
| Certificate after closing the browser | **No source found** | [A week](https://raw.githubusercontent.com/chromium/chromium/main/components/security_interstitials/content/stateful_ssl_host_state_delegate.cc), per address and certificate | [Forgotten](https://bugzilla.mozilla.org/show_bug.cgi?id=1813868) | Unknown |
| Microphone permission after closing | Asked again, unless the site is set to Allow (aA menu) | Expected to stay | Unknown | Unknown |

**iPhone, in detail**
- WebSocket refused: [Apple's forum, iOS 26 beta](https://developer.apple.com/forums/thread/792842) (seen only through a search
  summary), [Cockpit](https://cockpit-project.org/running/safari), [WebKit 145819](https://bugs.webkit.org/show_bug.cgi?id=145819),
  [Galene](https://github.com/jech/galene/issues/18), [AllStarLink](https://github.com/AllStarLink/asl-web-ui/pull/55) (its author
  did not test it). Most are old. The page tries it, gives up on a refusal or after 4 s, and uses POST.
- [WebKit 308073](https://bugs.webkit.org/show_bug.cgi?id=308073) (iOS 26.3, open): after the background a new socket to a home
  address may hang, while requests work. One more reason to treat POST as equal, not as a fallback.
- [The microphone stops when the page is hidden](https://bugs.webkit.org/show_bug.cgi?id=226620). The phone must lie there
  with the page open. The page opens the microphone again when it comes back.
- Turning echo cancelling off [works](https://bugs.webkit.org/show_bug.cgi?id=179411). It must be off: it eats singing.

**Android**
- Chrome's question about [the local network](https://developer.chrome.com/blog/local-network-access) should not come, because
  the page itself is already on it. Whether Chrome keeps the microphone with the screen off: the reports disagree.

**WebRTC** was not built or looked into further (this from general knowledge): all four have it. It would need its own server part, and it changes the voice (Opus, its own
buffer that stretches time), unless its data channel is used. Worth it only if POST fails on a real iPhone.

## Which way to the phone

| | Costs | Privacy | Without internet | Verdict |
|---|---|---|---|---|
| **Own certificate, accepted by hand** | Nothing. A frightening warning on every phone, on some again and again | Nothing leaves the house | Works | **Recommended**, if real iPhones agree |
| A real certificate for a name that points to the home address ([as Plex does](https://words.filippo.io/how-plex-is-doing-https-for-all-its-users/)) | A domain, a name server that always runs, renewals; [50 certificates a week](https://letsencrypt.org/docs/rate-limits/) per domain. Some routers block such names | The name gives away the home address, and certificates are public | Probably not: nobody answers for the name | The way out if Safari refuses. No warning, and WebSocket everywhere |
| [Let's Encrypt for an address](https://letsencrypt.org/2026/01/15/6day-and-ip-general-availability.html) | Nothing | – | No | Not for home addresses, as far as I can tell |
| Own authority [installed on the phone](https://support.apple.com/en-us/102390) | Several steps in the settings of each phone | The phone then trusts it for **every** site | Works | Not for guests |
| A small app | Two apps, two stores, yearly fees, upkeep | Good | Works | Best microphone, by far the most work |
| Chrome's flag for insecure pages | A hidden setting on each phone | Weakens the browser | Works | No iPhone; only for developing |

The rows on the app and the flag are from general knowledge; no source was looked up.

## How it would sit in the app

- **A second `AudioBackend` beside PortAudio**, and a small one in front that joins their devices. `MicEngine` stays as it is.
  The app makes its backend in one place: `apps/desktop/src-tauri/src/sound.rs:67`.
- **HTTPS on a second port** in the server the phones already use; the songbook stays on 4747 without a warning. Only
  "use this phone as a microphone" leads to the other port. It needs a key of its own per phone: today's spike lets anybody in the
  Wi-Fi send as any phone.
- **Identity**: the device id is the phone's id from the songbook, so a phone keeps its player across evenings. A
  phone that comes, goes or is silent for 5 s looks like a USB microphone that was plugged in or pulled out.
- **Who holds which**: the phone's owner is known, so the plan of microphones can give a phone to its own singer first, and real
  microphones to the rest.
- **Delay**: 150 ms known, plus the phone's own. `InputAccess` cannot say a device's extra delay yet. Each phone is calibrated once,
  as a microphone is today.
- **Monitoring** must leave phones out.

### Where the app assumes four

Found by reading only; nothing was changed. Eight singers are a piece of work of their own, with or without phones.

**Fixed at four**
- `crates/uk-core/src/players/player_config.rs:162` `MAX_PLAYERS`, and four default colours.
- `crates/uk-store/src/documents.rs:237`: saved players of another number are replaced by new ones. **Raising the limit alone wipes
  the saved microphones**; it needs a migration.
- `crates/uk-app/src/floor.rs:15` `SLOTS = [1, 2, 3, 4]`: players 5 to 8 would silently never sing.
- `crates/uk-songbook/src/game_command.rs:163`; `crates/uk-songbook/pages/sofa/song.js:3,120`; `room.js:75`.
- `packages/sofa/src/library/words.ts:32,39`; `singers-choice.tsx:61`; `apps/desktop/src-tauri/src/stage.rs:194`; texts in `en.json`, `pl.json`.
- `crates/uk-core/src/game/duet_voices.rs:69`: a duet without chosen voices takes the first two.

**Drawn for four**: `packages/game-view/src/layout.ts:73-126` (eight lanes are about 88 px each at 1080p: not usable, **it needs a design**),
`lane.ts:6`, `draw-result.ts`, `draw-stages.ts:97-105`, `apps/desktop/src/styles/tv.css:145-150`, `tv/fit.ts:5`, the phone's `look.css:41`, `evening.css:23`.

**Works, but worse**: at most two channels per device (`mic_engine.rs:136,335`); "10 dB louder than every other" (`voice.rs:38,76`) with eight open
microphones in a room; "Calibrate all" takes about 80 s; some of eight colours are close to each other.

**Free of a limit**: `mic_plan.rs`, `game_session.rs`, `MicEngine`, `MonitorMixer`, `Voices`, `desk.rs`, `stage.rs`, `room.rs`, the database.

**Fix four in tests and texts**: `documents_tests.rs`, `desk_tests.rs`, `mic_identity_tests.rs`, `mic_presence_tests.rs`, `game_screens_tests.rs`,
`mics_tests.rs`, tests of the game view, `docs/ui/README.md` rule 2, `docs/plan.md`, `README.md`. Not looked at: `settings_backup.rs`, PortAudio's own limits.

## What the owner must check by hand

This serves the page to the home Wi-Fi, so **only after the owner has said yes**. One iPhone and one Android phone are enough.

1. On the computer, in the folder of the project, with the computer's own Wi-Fi address (Settings → Wi-Fi) instead of `<address>`:
   ```sh
   tools/heavy.sh cargo build --release --manifest-path spikes/phone-mic/Cargo.toml
   spikes/phone-mic/target/release/phone-mic serve --address <address>
   ```
   Leave it open. Ctrl+C ends it.
2. On the phone, in the same Wi-Fi, open `https://<address>:4848/`. The browser warns. iPhone: *Show Details*, then *visit this website*.
   Android: *Advanced*, then *Proceed*. **If there is no way past the warning, stop: that is the answer for this phone.**
3. Press the button and allow the microphone. Sing. The note on the page should follow. The list says what works; the line about
   the "fast way" or the "second way" is the important one.
4. Let it run for five minutes beside the TV. *Came too late to count* should stay under 1 %. Look whether the screen stays on.
5. Go to another app and back, then lock and unlock the phone. Does the note follow again by itself?
6. Close the browser completely and open the address again. Does the warning come back? Does it ask for the microphone again?
   Try once more the next day.
7. At the bottom, press the button for the report, copy the text and send it to the thread.

## Untested

- Any real phone: the warning, the microphone, its own delay and whether that is the same each time, calls, battery, heat.
- Real Wi-Fi, above all eight phones on one router, and phones that save power.
- The TV and seven other singers in the phone's microphone. A phone lying on a table hears everybody.
- Safari, Firefox and Samsung Internet; Windows and macOS as the computer. The browser runs switched the certificate check off.
- A phone that records at 44.1 kHz was only run for some seconds, not measured.
