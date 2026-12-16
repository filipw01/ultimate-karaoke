# Parity with the old editor

> **Status:** Current · **Last updated:** 2026-12-16

Everything the editor does today, where it is in the old component, and who does it in the new one. This is the checklist
of Phase 4 ([plan](../../docs/plan.md)): the new editor replaces the old one when every row works.

Sources: `creator/docs/features/` `overview.md` (Piano Roll Editor, Playback & Audio, Loop & Navigation), `shortcuts.md`,
`segment-regenerate.md`, `cleanup-sections.md`, `creator/docs/development/release-checklist.md`, and the component itself,
which does more than they say.

- **Lines** are those of `creator/frontend/src/components/Step4Editor.svelte` unless a file is named.
- **Kind**: `model` is built here and tested. `view` draws, hit-tests, scrolls and shows windows. `audio` is the Rust core
  (the web view plays and records nothing). `engine` is a call to the Python engine, with `packages/engine-client`.
- **Tests** are `file: name` in `test/`, where the name is a `describe` or a `test`. `test/parity.test.ts` checks that every
  command and every test named in a model row exists.

## Notes

| Feature | Lines | Kind | Command | Tests |
|---|---|---|---|---|
| Move notes: drag, ←/→ ±1 beat, Shift ±4 | 3512–4530, 7225–7270 | model, view | `moveNotes` | `edit: moving`, `keymap: the arrows` |
| Drag with Shift: pitch locked | 3906 | view | passes no pitch to `moveNotes` | |
| Pitch ±1 semitone, octave with Shift or Ctrl | 7225–7270 | model | `moveNotes` | `edit: moving`, `keymap: the arrows` |
| Stay inside the song; a group keeps its distances | 230–247, 7229 | model | `moveNotes` `songBeats` | `edit: a group stops at the ends of the song, and keeps its distances` |
| Resize right and left edge: drag, Ctrl+←/→, Ctrl+Shift+←/→ | 3512–4530, 7178–7223 | model, view | `resizeNote` | `edit: resizing` |
| Move the boundary of two touching notes: drag, Shift+Alt+←/→ | 4599–4625, 7143–7176 | model, view | `moveBoundary` `touchingPair` | `edit: the boundary of two notes that touch; both keep a beat` |
| Split: S (at the playhead), menu | 5967–6010, 7462 | model | `splitNote` | `edit: splitting`, `keymap: S splits at the playhead inside the note, else in the middle` |
| Merge with the next or previous note: J, Shift+J, menu | 6140–6210 | model | `mergeNote` `mergePartner` | `edit: merging` |
| Delete: Delete, Backspace, menu | 5949–5966, 7414–7460 | model | `deleteNotes` `deleteSelected` | `edit: deletes notes and line breaks; ids aren't used again` |
| New note: N under the mouse, menu on an empty place | 6100–6138, 7486 | model | `insertNote` | `edit: a new note: "word", four beats, selected`, `keymap: N puts a note under the mouse` |
| New note from the vocal trace: right-click on a frame | 4798–5043 (trace hit), 11029 | model, view | `noteFromTrace` `insertNote` | `edit: from the vocal trace: the stretch with the pitch that was clicked` |
| Type: normal, golden, rap, golden rap, freestyle | 6011–6058, menu 10890 | model | `setNoteType` `noteTypeOf` | `edit: type` |
| Each type's own look | 2416–3510 | view | `noteTypeOf` says which | |
| Text: in the menu, or E and type | 6457–6472, 10815–10830 | model, view | `setText` `endTyping` | `edit: text` |
| "End of word" | 6212–6236, 10840 | model | `setWordEnd` | `edit: the end of a word` |
| Fix: spaces before syllables go behind the one before | 6237–6267, 10401, 11242 | model, view | `fixSpaces` | `edit: Fix spaces` |
| Play a note's pitch: P, Tab, menu | 6474–6504 | model, audio | `secondsOf` | `edit: a note's length in seconds` |
| Drag pitch preview: hear the pitch while moving | 4535–4587, 7245 | audio | | |
| Tooltip with the pitch and the problem | 2366–2412, 10487 | view | `chartProblems` (packages/chart) | |
| The selected note's data in the toolbar and panel | 10212, 10747 (`SelectionPanel.svelte`) | view | `selectedNotes` | |

## Line breaks

| Feature | Lines | Kind | Command | Tests |
|---|---|---|---|---|
| Add: menu | 6081–6099 | model | `insertBreak` | `edit: a new one is selected` |
| Drag, ←/→ by grid lines | 452–476, 3906 | model, view | `moveBreak` `nudgeBreak` | `edit: line breaks` |
| Delete: key, menu | 7420–7433, 10785 | model | `deleteNotes` | `edit: deletes notes and line breaks; ids aren't used again` |
| Whose it is, in a duet | 1651–1660, 10785–10812 | model | `setBreakSinger` | `duet: whose a line break is` |

## Selecting

| Feature | Lines | Kind | Command | Tests |
|---|---|---|---|---|
| Click; click on a group to drag it | 3512–3905, 4331 | model, view | `selectNote` `pressNote` | `select: clicking` |
| Ctrl+click: in and out | 3512–3905 | model | `toggleNote` | `select: Ctrl+click puts a note in and takes it out` |
| Rubber band: Ctrl+drag | 249, 3894, 4493–4530 | model, view | `selectBox` | `select: rubber band` |
| All: Ctrl+A; in a duet a window asks whose | 1638–1650, 7003, 11245 (`SelectAllModal.svelte`) | model, view | `selectAll` | `select: all notes, without line breaks`, `select: in a duet the user says whose` |
| All of one singer: menu | 1662–1667, 10867 | model | `selectSinger` | `select: in a duet the user says whose` |
| Next and previous: Tab, Shift+Tab | 7285–7304 | model | `selectNext` | `select: Tab goes along the notes, not over line breaks, and stops at the ends` |
| Extend to the touching note: Alt+←/→ | 7115–7141 | model | `extendSelection` | `select: Alt+arrow adds the note that touches, again and again` |
| At the playhead: Y, double click | 6808–6825, 10519 | model | `selectAtPlayhead` | `select: Y: the note at the playhead, else the one starting nearest` |
| Nothing: Escape, click on an empty place | 477, 7383–7412 | model | `clearSelection` `pressEmpty` `escape` | `select: the menu on an empty place drops one note, but keeps a group`, `keymap: Escape ends one thing after the other` |
| A flag or a cleanup range | 477, 3512–3905 | model | `selectFlag` `selectCleanup` | `select: one kind at a time` |
| Cursors for move and resize | 4105–4330 | view | | |

## Clipboard, undo

| Feature | Lines | Kind | Command | Tests |
|---|---|---|---|---|
| Cut, copy; the notes follow the mouse until a click places them | 4628–4690, 4798 | model, view | `cut` `copy` `cancelPaste` | `clipboard: copy and paste`, `clipboard: cut and paste` |
| Paste: click, menu, Ctrl+V (mouse, flag, playhead) | 4692–4758, 7026 | model | `paste` `pasteBeat` | `clipboard: copy and paste`, `clipboard: Ctrl+V pastes under the mouse, else at the selected flag, else at the playhead` |
| Undo, redo: 50 snapshots of notes, BPM, GAP, downbeat, START, END, headers, cleanup ranges | 1862–1948 | model | `undo` `redo` | `history: undo and redo bring back notes, BPM, GAP, downbeat, headers and cleanup ranges`, `history: at most 50 steps` |

## Duet

| Feature | Lines | Kind | Command | Tests |
|---|---|---|---|---|
| Make a duet, rename the singers, solo again | 1600–1626, 11250 (`DuetModal.svelte`) | model, view | `makeDuet` `renameSingers` `makeSolo` `noteCounts` | `duet: making and unmaking` |
| Switch the singer you edit: D, chips | 1669–1685, 7306, 10426 | model | `setActiveSinger` | `select: another singer: their notes and the linked ones stay selected` |
| Only their notes can be clicked and changed | 1597 | model, view | `isEditable` | `select: in a duet only what the active singer sings` |
| Move to the other singer, link, unlink, only one: menu | 1628–1649, 10867–10888 | model | `moveToSinger` `linkSingers` `unlinkSingers` `onlySinger` `singerActions` | `duet: whose a note is` |
| New and pasted notes are the active singer's | 1600–1612 | model | `insertNote` `paste` | `edit: in a duet it is the active singer's`, `clipboard: in a duet the pasted notes are the active singer's` |
| Colours, the other singer's notes below | 2416–3510 | view | `SINGER_COLORS`, `byActiveSinger` (packages/chart) | |

## Grid: BPM, GAP, downbeat, metronome

| Feature | Lines | Kind | Command | Tests |
|---|---|---|---|---|
| BPM field: everything stays at its moment | 1823–1837, 2246–2316, 10326 | model | `setBpm` | `timing: BPM` |
| A warning under 200, refused under 100 | 2246–2287 | model, view | `bpmConcern` | `timing: below 100 refused, below 200 to confirm` |
| Tapper: click or Enter, live BPM, ×1–×8, reset | 1343–1400, 10598–10660 | model, view | `tap` `tappedBpm` `multipliedBpm` `applyTappedBpm` | `timing: the tapper` |
| Tapper: play/pause, jump to GAP, metronome muted meanwhile | 10598–10660, 1196 | view, audio | | |
| GAP: button or Ctrl+G, then a click on a grid line | 2124–2143, 2223–2239, 3512, 10344 | model, view | `togglePick` `pick` `setGap` | `timing: GAP`, `timing: picking on the canvas` |
| Grid lines; snapping depends on the zoom | 2223–2245, 425 | model, view | `gridStep` `snapTo` `beatsPerQuarter` | `timing: the grid on the screen` |
| Grid alignment: Ctrl+B shows the downbeat diamonds, drag one | 290–311, 3598, 4037, 4406–4465 | model, view | `toggleAlign` `alignGrid` `downbeatBeat` | `timing: grid alignment` |
| Downbeat: pick it on the canvas | 1196–1340, 11172 | model, view | `pickDownbeat` `togglePick` | `timing: a picked beat starts the measures` |
| Time signature, speed ×2 ÷2, reset | 1196–1340, 11172–11236 | model | `setMetronome` `metronomeIntervals` `resetDownbeat` | `timing: downbeat and metronome` |
| `#DOWNBEATOFFSET`, `#METRONOME…` kept in the file | 2007–2020, 9640–9710 | model | `saveRequest` `openChart` | `files: headers: START, END and the downbeat only if they are set`, `files: the downbeat: anchor (0 too), time signature, speed` |
| Metronome clicks, accent on the downbeat: 0 | 8149–8199, 10503 | audio | `metronomeIntervals` | |
| START: pick, remove, warning after the first note | 2144–2175, 10354–10375 | model, view | `setStart` `firstNoteSec` `startPastFirstNote` `pick` | `timing: START and END` |
| END: pick (Ctrl+E), remove | 2176–2200, 10377–10399 | model, view | `setEnd` `pick` | `timing: START and END` |
| BPM calibration with beat markers | 1403–1550, 2317–2357, 10663 | — | not built: the button is commented out, nobody can reach it | |

## Markers, loop, finding places

| Feature | Lines | Kind | Command | Tests |
|---|---|---|---|---|
| Flags: add (menu), drag, ←/→, delete; kept with the song | 316–450, 11006 | model, view | `addFlag` `moveFlag` `nudgeFlag` `deleteFlag` `flagsJson` | `markers: flags`, `files: flags and session notes the app kept; ids never meet` |
| Session notes, kept with the song | 1560–1566, 11256 | model, view | `setSessionNotes` `unsaved` | `markers: session notes` |
| Loop: L, button, Ctrl+drag on the ruler, handles | 3678–3710, 4465–4490, 9501–9537 | model, view | `toggleLoop` `setLoop` `moveLoopEdge` `clearLoop` | `markers: the loop` |
| Playback goes round in the loop | 7498–7560 | audio | `loopMs` | |
| `,` `.` to song start, GAP, loop, START, END; with Shift also line breaks, flags, cleanup | 6826–6890 | model, audio | `nextPlace` | `markers: places` |
| ⚠ button: the next problem | 2366–2412, 10415 | model, view | `nextProblem` | `markers: the next problem` |
| Problems marked on the canvas and the bottom bar | 2416–3510, 11076 | view | `chartProblems` (packages/chart) | |
| Find: Ctrl+F, Enter, Shift+Enter, Escape | 1551–1559, 10560 (`FindWidget.svelte`) | model, view | `findNotes` `nextMatch` | `markers: find` |
| Jump to 0 and to GAP: buttons | 10439–10440 | audio | | |

## Cleanup ranges and recording

| Feature | Lines | Kind | Command | Tests |
|---|---|---|---|---|
| Add: menu on the waveform; inside a loop the loop | 672–715, 10980 | model, engine | `addCleanup` | `cleanup: adding` |
| Drag, resize; arrows, Shift ×4, Ctrl end, Ctrl+Shift start | 523–598, 3930–3975, 4331 | model, view | `moveCleanup` `nudgeCleanup` | `cleanup: moving` |
| Split, join | 834–944, 10933 | model | `splitCleanup` `joinCleanup` `joinable` | `cleanup: splitting and joining` |
| Delete; empty a recorded one | 764–832 | model, engine | `deleteCleanup` `setRecorded` | `cleanup: deleting, emptying, recording` |
| The edited vocals always fit the ranges: create, mute, restore, delete | 493–512, 716–762 | model, engine | `audioEdits` | `cleanup: the edits of the vocals` |
| Saved and loaded, old formats too | 620–670 | model | `readCleanup` `storedCleanup` | `cleanup: reading what the engine stored`, `files: cleanup ranges` |
| "Cleaned" audio made on save (older way) | 2035–2085 | engine | `generateCleanedAudio`; not needed when `audioEdits` is sent at once | |
| Record a range: arm, pre-roll, record, listen, use, retry, discard | 8646–8919, 10040–10165 | audio, view, engine | `editVocal` with `splice`, then `setRecorded` | |
| Recording: microphone, level, gain, overload warning | 8229–8547, 10060–10095 | audio, view | | |
| Recording: recognize the words, go on to the AI window | 8568–8645, 8920–8962, 10107–10140 | engine, view | `previewRecording` | |

## Regenerating a range, vibrato

| Feature | Lines | Kind | Command | Tests |
|---|---|---|---|---|
| Open for a cleanup range or the loop; the loop goes there | 5066–5180, 10933 | model, view | `loopRange` `loopMs` | `markers: in ms, not before the song; and on a range` |
| Window: move, play the range, language, model, source | 5181–5184, 5777, 5861–5883, 11300–11396 | view, audio | | |
| Recognize the words, edit them, hyphenate | 5532–5578, 5781–5855 | engine, view | `previewSegment`, `hyphenateLyrics` | |
| Make notes of them; they replace those of the range | 5579–5776 | model, engine | `replaceRange` | `edit: generated notes` |
| One go: without looking at the words | 5856 | — | not built: an unused stub in the component, "phase 2" in the docs | |
| Vibrato: window with a suggestion, tolerance, preview | 5193–5465, 11398 | engine, view, audio | `suggestVibrato` | |
| Vibrato: split the note by pitch | 5466–5531 | model | `splitByPitch` | `edit: by pitch (the vibrato window)`, `edit: by pitch: every part has a beat, and there are no more parts than beats` |
| "Analyze 5 s" and the live words | 7608–8078, 10444 | — | not built: nothing calls it | |

## Files

| Feature | Lines | Kind | Command | Tests |
|---|---|---|---|---|
| Open what `/api/editor-data` returns | 9621–9915 | model, engine | `openChart` | `files: opening`, `roundtrip: the shared charts` |
| Other headers (`#YOUTUBE`, `#COVER`, `#GENRE` …) are kept | 9625–9668, 1995 | model | `openChart` `saveRequest` | `files: notes, headers, START, END and what belongs to the song`, `roundtrip: the shared charts` |
| Save: 800 ms after a change, every 10 s, Ctrl+S, on leaving | 1950–2085, 2115, 9930–9990 | model, view, engine | `saveRequest` `unsaved` `markSaved` | `files: saving` |
| Reload the last saved | 2090–2099 | model, view | `openChart` | `files: opening` |
| Text view: the whole chart, edit, apply | 6316–6456, 11278 | model, view | `chartText` `applyChartText` | `files: as text`, `roundtrip: the shared charts` |
| Title, artist, language and tags changed in the text are saved by the engine first | 6398–6452 | model, engine | `applyChartText` | `files: title, artist, language, tags` |
| Draft or done, tags | 10204 (`SongTags.svelte`) | model, view, engine | `setSong` | `files: title, artist, language, tags` |
| Song files: folder, artwork, video | 10204 (`SongFiles.svelte`) | view, engine | | |
| Backups: list, restore, one made on opening | 9930, 10410, 10577 (`BackupModal.svelte`) | view, engine | `openChart` after a restore | |
| USDB's chart offered in place of the generated one | 2101–2113, 10571 (`UsdbChartOffer.svelte`) | view, engine | `openChart` after it | |
| Resume: zoom, scroll, playhead, volume, speed, source, switches | 1071–1112, 9800–9890 | view | | |

## Playback and sound

| Feature | Lines | Kind | Command | Tests |
|---|---|---|---|---|
| Play, pause: Space, button; not twice while held | 6574–6723, 6911 | audio | | |
| Seek: click, ←/→ ±5 s, Shift ±1 s while playing | 6724–6807 | audio | | |
| After stop and seek, the sound is where the playhead is (also in files over 10 MB) | 6724–6807 | audio | | |
| Drag the playhead: grains of sound and MIDI | 9443–9498 | audio, view | | |
| Speed 0.25 to 1 with the pitch kept | 8081–8091, 10470 | audio | | |
| Source: vocals, edited, full mix | 1112–1122, 6268–6315, 10478 | audio, view | | |
| Volume, mute the vocals | 8216–8228, 10483 | audio | | |
| MIDI tones: 9; in a duet of one singer or both | 8092–8148, 8200–8215, 10491–10501 | audio | | |
| Microphone: M, level, gain, choice of device | 8229–8560, 8963–8978, 10223–10250 | audio, view | | |
| Your pitch on the notes, hits, tolerance ±1/2/3 | 8979–9073, 2416–3510 | audio, view | | |
| Sung blocks: show (Shift+M), clear, export | 9073–9083, 9388–9442, 10257–10265 | view | | |
| Vocal trace: V; show (Shift+V), clear | 9084–9270, 10269–10300 | audio, view | `noteFromTrace` uses its frames | |
| Pitch line of the whole song, kept by the engine | 9273–9387, 10302 | audio or engine, view | | |
| "MIC" and "VOCAL" badge | 10536 | view | | |
| Waveform: 750 peaks a second, height, on/off | 9550–9620, 10183, 10543 | audio, view | | |

## The view

| Feature | Lines | Kind | Command | Tests |
|---|---|---|---|---|
| Canvas: ruler, grid, notes, lyrics, markers, playhead | 2416–3510 | view | | |
| Pitches shown: around the notes, two octaves at least | 1710–1726 | model | `pitchRange` | `view: the pitches to show: around the notes, two octaves at least` |
| Zoom: wheel, buttons, slider; the middle stays | 6505–6529, 10172, 10549 | view | | |
| Bottom bar: scroll, loop, playhead, flags, where each singer sings, problems | 6530–6573, 11076–11140 | model, view | `scrollRange` | `view: the beats to scroll through` |
| Follow the playhead or stay | 1123–1195, 10455 | view | | |
| A moved note stays on the screen; scrolling at the edges while dragging | 111–229 | view | | |
| ←/→ with nothing selected scroll | 130, 7272–7281 | view | | |
| Menus: note, line break, group, flag, range, waveform, empty place | 4762–5064, 10770–11070 | view | | |
| Toolbar layout: hide tools | 275–290 (`EditorLayoutMenu.svelte`) | view | `EDITOR_TOOLS` (packages/chart) | |
| Help window | 11238 (`EditorHelpModal.svelte`) | view | `KEY_MAP` can fill its list | |
| Every shortcut | 6893–7497, 1394, 2115 | model, view | `KEY_MAP` `keyName` `lookUpKey` `runKey` | `keymap: every shortcut of creator/docs/features/shortcuts.md is in the map`, `keymap: the arrows` |
| No editing while playing; windows have their own keys | 6893–6980 | model | `lookUpKey` | `keymap: while the song plays nothing is edited`, `keymap: windows have keys of their own` |

From the release checklist, the rest isn't the editor's: upload, separation, transcription, generation and the song folder.
Its editor lines are above: opens with notes, sound in step with the notes, right position after a seek, autosave and tags.

## Where the model differs from the component

The component is wrong here; each has a test for the new behaviour.

**Undo and saving**
- A click without a drag, and a command that changes nothing, are no undo steps and nothing to save.
- A BPM change can be undone. The component emptied the history, although the snapshots hold BPM and GAP. Flags and the loop
  go back with it.
- START, END, picking or dragging the downbeat, time signature, speed and reset are undo steps.
- A refused cleanup range leaves no undo step.
- The text view is checked before anything changes; its BPM and GAP are undone with the notes.

**Selecting**
- One kind at a time: notes or a line break, a flag, or a cleanup range. Escape also drops a flag.
- After Ctrl+click took out the last clicked note, another selected one is the one acted on (Delete did nothing).
- Alt+arrow can be pressed again and again (the second press moved the notes).
- Ids are never used twice, and stay after a BPM or GAP change, so the same notes stay selected.
- The next ⚠ after one was solved is the next one, not the one after.

**Notes**
- Ctrl+arrow with several notes selected does nothing (it moved them).
- Zoomed out, Ctrl+arrow and the boundary go by beats (they did nothing), and a BPM or GAP change never rounds to eighths.
- A dragged group isn't squeezed at the edge of the visible pitches.
- Copied freestyle notes stay freestyle; pasted notes have a singer at once.
- Merging into a longer note keeps the longer end.
- The vibrato split writes `~` and `~ ` like a split (it wrote ` ~`, the old style).
- Fix looks at each singer alone in a duet.
- A note or line break past the song's end isn't pulled back by an arrow key to the end, only kept from going further.
- A moved line break takes its end along. Line breaks and flags can go anywhere while the song's length is unknown.
- Notes are kept in song order.

**Grid and headers**
- `#DOWNBEATOFFSET` is only written when it is set (every saved chart got one). Reset removes it; picking changes it.
- A downbeat at beat 0 is read. A BPM change doesn't make one. Between two beats it is saved with two decimals.
- The loop stays at its moment when BPM or GAP change.
- Ctrl+B shows the downbeat diamonds, also without the metronome and without a downbeat set. The docs have the shortcut, the
  component doesn't.
- `#GAP:0` and a removed `#END` in the text view count.
- Headers with other characters in their name (`##VIDEO:`) are kept.

**Cleanup ranges**
- Undo changes the edited vocals too, through `audioEdits` (only the ranges changed). A recording that was deleted doesn't
  come back: only its range does.
- An arrow on a recorded range does nothing (it scrolled).

## As today

- ←/→ with nothing selected scroll while paused and seek while playing. `shortcuts.md` and the help say they always seek:
  the docs are wrong, not the component.

To be decided:

- Merging over a line break leaves it inside the note; the ⚠ then shows it.
- Splitting and merging again leaves the `~` in the text (`love~ `).
- The loop is dragged with Ctrl on the ruler; `overview.md` says Shift.
