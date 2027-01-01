# What the editor does, and who does it

> **Status:** Current · **Last updated:** 2026-12-17

Everything the editor does, and which package does it, with its tests. The list was made from an earlier editor in one Svelte
component, so that nothing it could do was lost ("the earlier editor" and "before" below), and from `creator/docs/features/`:
`overview.md` (Piano Roll Editor, Playback & Audio, Loop & Navigation), `shortcuts.md`, `segment-regenerate.md`,
`cleanup-sections.md`.

- **Kind**: `model` is built here and tested. `view` is built in [packages/editor-view](../editor-view) and tested: drawing,
  hit-testing, gestures, scrolling. `app` is left for `apps/desktop`: buttons, fields, menus, windows. `audio` is the Rust
  core (the web view plays and records nothing that is heard; the preview's video is silent and follows the core's clock). `engine` is a call to the Python engine, with `packages/engine-client`.
- **Tests** are `file: name` in `test/`, or `view/file: name` in `packages/editor-view/test/`, where the name is a `describe`
  or a `test`. `test/parity.test.ts` checks that every model and view row names its functions and tests, and that they
  exist. The functions are the model's, the view's or those of packages/chart.
- **Editor** says whether the whole editor ([packages/editor](../editor)) has it, so the user can do it:
  `✔` with its tests (`editor/file: name` in `packages/editor/test/`) or, where there is only something to see, `demo`;
  `✔` alone where the model's or the view's tests are all there is to test; `open` with what it waits for;
  `—` not built on purpose. `Differs` and the
  reason where it is different on purpose. What only the core can do (that it is heard, in step with the playhead) is
  ticked as asked for at the right moment and shown right; it has to be heard once the app has `EditorSound`.

## Notes

| Feature | Kind | Command | Tests | Editor |
|---|---|---|---|---|
| Move notes: drag, ←/→ ±1 beat, Shift ±4 | model, view | `moveNotes` `pointerDown` `pointerMove` `pointerUp` `cancelGesture` | `edit: moving`, `keymap: the arrows`, `view/gestures: dragging notes`, `view/gestures: taken back: everything is as before` | ✔ `editor/keys: Drag`, `editor/keys: Shift+←/→` |
| Drag with Shift: pitch locked | view | `pointerMove` passes no pitch to `moveNotes` | `view/gestures: with Shift the pitch stays` | ✔ `editor/keys: Shift+Drag` |
| Snapping: what is dragged goes to notes, line breaks, flags, the loop and the playhead within seven pixels; N switches it, Alt while dragging leaves it out | view, app | `snapBy` `marksFor` `markUnder` `pointerMove` | `view/gestures: a note goes to the one beside it, with either end, as one undo step`, `view/gestures: not when it is switched off, nor with Alt, also pressed on the way; then beat by beat` | ✔ `editor/keys: Option+Drag`, `editor/keys: N` |
| Pitch ±1 semitone, octave with Shift or Ctrl | model | `moveNotes` | `edit: moving`, `keymap: the arrows` | ✔ `editor/keys: Shift+↑` |
| Stay inside the song; a group keeps its distances | model | `moveNotes` `songBeats` | `edit: a group stops at the ends of the song, and keeps its distances` | ✔ |
| Resize right and left edge: drag, Ctrl+←/→, Ctrl+Shift+←/→ | model, view | `resizeNote` `hitAt` `pointerMove` | `edit: resizing`, `view/hit: a note's body and its edges, five pixels wide`, `view/gestures: of one note` | ✔ `editor/keys: Ctrl/Cmd+Shift+←/→` |
| Typed values in the inspector: syllable, end of word, pitch, beat, length, kind; of several notes all at once | model, view, app | `setLength` `moveNotes` `setLyric` `setWordEnd` `setNoteType` `pitchOf` | `edit: the length of all selected notes`, `view/viewport: of a pitch` | ✔ `editor/inspector.browser: each value of a note is typed; each is an undo step`, `editor/inspector.browser: several notes: all change together, and where they differ it says so` |
| Move the boundary of two touching notes: drag, Shift+Alt+←/→ | model, view | `moveBoundary` `touchingPair` `hitAt` `pointerMove` | `edit: the boundary of two notes that touch; both keep a beat`, `view/hit: where two selected notes touch, at the height of either`, `view/gestures: where two selected notes touch, both` | ✔ `editor/keys: Shift+Option+→` |
| Split: S or Ctrl+B (at the playhead), menu | model | `splitNote` | `edit: splitting`, `keymap: S and Mod+B split at the playhead inside the note, else in the middle` | ✔ `editor/keys: S`, `editor/parts: of one note` |
| The blade: B, then a click splits the note there; a dashed line shows where; A or Escape puts it away | view, app | `splitNote` `cutAt` `pointerDown` `drawFrame` | `view/gestures: a click splits the note there, at a whole beat, as one undo step`, `view/gestures: a second click there, one at the edge, and a note of one beat change nothing`, `view/draw: where the blade cuts, and what something has snapped to` | ✔ `editor/keys: B`, `editor/session: the blade ends with Escape before the selection; snapping is kept for all songs` |
| Merge with the next or previous note: G, Shift+G, menu | model | `mergeNote` `mergePartner` | `edit: merging` | ✔ `editor/keys: G`, `editor/keys: Shift+G` |
| Delete: Delete, Backspace, menu | model | `deleteNotes` `deleteSelected` | `edit: deletes notes and line breaks; ids aren't used again` | ✔ `editor/keys: Delete / Backspace` |
| New note: Shift+N under the mouse, menu on an empty place | model, view, app | `insertNote` `keyContext` `openMenu` | `edit: a new note: "word", four beats, selected`, `keymap: Shift+N puts a note under the mouse`, `view/gestures: what the keys need to know` | ✔ `editor/session: a press elsewhere closes it; its entries run commands` |
| New note from the vocal trace: right-click on a frame | model, view, app | `noteFromTrace` `insertNote` `menuTargetAt` | `edit: from the vocal trace: the stretch with the pitch that was clicked`, `view/hit: the menu offers the note of the whole stretch` | ✔ `editor/voices: a note is made from the trace where it is clicked`. Differs: a pause in the singing ends the stretch |
| Type: normal, golden, rap, golden rap, freestyle | model | `setNoteType` `noteTypeOf` | `edit: type` | ✔ `editor/parts: of several notes` |
| Each type's own look | view | `drawFrame`; `noteTypeOf` says which | `view/draw: each type in its colours, with its sign above`, `view/draw: the syllable, with a dot for a space at its end; none when it wouldn't fit`, `view/draw: selected, cut, hollow` | ✔ |
| Text: in the menu, or E and type | model, app | `setText` `endTyping` | `edit: text` | ✔ `editor/session: E: the menu at the note with the syllable to write; one undo step` |
| Text on the note itself: double click or Enter, Tab and Shift+Tab to the next and previous syllable, Escape | model, view, app | `setLyric` `nextLyric` `lyricOf` `lyricAt` | `edit: a word ends where it ended; each note is one undo step`, `edit: the next syllable: over line breaks and held notes, not past the ends`, `edit: in a duet along one singer and what both sing; whose a note is stays`, `view/hit: what the blade cuts, and what a double click writes` | ✔ `editor/session: writing on the notes: Tab to the next syllable, each one undo step; Escape takes back only its own`, `editor/lyric.browser: Tab, Enter and Escape in the field on the note` |
| "End of word" | model | `setWordEnd` | `edit: the end of a word` | ✔ `editor/session: E: the menu at the note with the syllable to write; one undo step` |
| Fix: spaces before syllables go behind the one before | model, app | `fixSpaces` | `edit: Fix spaces` | ✔ demo: the window; the rest is the model's |
| Play a note's pitch: P, Tab, menu | model, audio | `secondsOf` | `edit: a note's length in seconds` | ✔ `editor/keys: P`, `editor/keys: Tab` |
| Drag pitch preview: hear the pitch while moving | view, audio | `pointerDown` `pointerMove` (the effects `tone`, `toneEnd`) | `view/gestures: on a note selects it and sounds its pitch while held`, `view/gestures: on the vocal trace sounds its pitch` | ✔ asked for at the right moment; to be heard with the app's sound |
| Tooltip: why a note is red, what its red dot means | view, app | `chartProblems` (packages/chart) `tipAt` | `view/hit: why a note is red, and what its red dot means` | ✔ demo |
| The selected note's data in the toolbar and panel | app | `selectedNotes` | | ✔ demo. Differs: a fixed place in the line at the bottom with the number of notes, "show" and "deselect", where the panel could be dragged and lay over notes |

## Line breaks

| Feature | Kind | Command | Tests | Editor |
|---|---|---|---|---|
| Add: menu | model | `insertBreak` | `edit: a new one is selected` | ✔ `editor/parts: of a line break, a flag, an empty place, what was copied` |
| Drag, ←/→ by grid lines | model, view | `moveBreak` `nudgeBreak` `pointerMove` `drawFrame` | `edit: line breaks`, `view/gestures: a line break`, `view/draw: line breaks; a selected one tells its beat` | ✔ |
| Delete: key, menu | model | `deleteNotes` | `edit: deletes notes and line breaks; ids aren't used again` | ✔ `editor/parts: of a line break, a flag, an empty place, what was copied` |
| Whose it is, in a duet | model | `setBreakSinger` | `duet: whose a line break is` | ✔ `editor/parts: of a line break, a flag, an empty place, what was copied` |

## Selecting

| Feature | Kind | Command | Tests | Editor |
|---|---|---|---|---|
| Click; click on a group to drag it | model, view | `selectNote` `pressNote` `pointerDown` `pointerUp` | `select: clicking`, `view/gestures: on a note selects it and sounds its pitch while held`, `view/gestures: into a group leaves only that note; up to three pixels of movement are still a click` | ✔ `editor/keys: Click` |
| Ctrl+click: in and out | model, view | `toggleNote` `pointerDown` | `select: Ctrl+click puts a note in and takes it out`, `view/gestures: with Ctrl puts a note in and takes it out` | ✔ `editor/keys: Ctrl/Cmd+Click` |
| Rubber band: Ctrl+drag | model, view | `selectBox` `pointerDown` `pointerUp` `drawFrame` | `select: rubber band`, `view/gestures: the rubber band` | ✔ `editor/keys: Ctrl/Cmd+Drag` |
| All: Ctrl+A; in a duet a window asks whose | model, app | `selectAll` | `select: all notes, without line breaks`, `select: in a duet the user says whose` | ✔ `editor/keys: Ctrl/Cmd+A` |
| All of one singer: menu | model | `selectSinger` | `select: in a duet the user says whose` | ✔ `editor/parts: singers in a duet` |
| Next and previous: Tab, Shift+Tab | model | `selectNext` | `select: Tab goes along the notes, not over line breaks, and stops at the ends` | ✔ `editor/keys: Tab`, `editor/keys: Shift+Tab` |
| Extend to the touching note: Alt+←/→ | model | `extendSelection` | `select: Alt+arrow adds the note that touches, again and again` | ✔ `editor/keys: Option+→` |
| At the playhead: Y, double click | model, view | `selectAtPlayhead` `doubleClick` | `select: Y: the note at the playhead, else the one starting nearest`, `view/gestures: a double click on an empty place selects the nearest note, on a note it changes nothing` | ✔ |
| Nothing: Escape; the menu on an empty place drops one note | model, view | `clearSelection` `pressEmpty` `escape` `openMenu` | `select: the menu on an empty place drops one note, but keeps a group`, `keymap: Escape ends one thing after the other`, `view/gestures: the menu selects what it is for; a group stays` | ✔ `editor/keys: Escape` |
| A flag or a cleanup range | model, view | `selectFlag` `selectCleanup` `pointerDown` | `select: one kind at a time`, `view/gestures: dragging a line break, a flag, a cleanup range` | ✔ |
| Cursors for move and resize | view | `cursorOf` | `view/hit: the cursor` | ✔ |

## Clipboard, undo

| Feature | Kind | Command | Tests | Editor |
|---|---|---|---|---|
| Cut, copy; the notes follow the mouse until they are pasted | model, view | `cut` `copy` `cancelPaste` `drawFrame` `menuTargetAt` | `clipboard: copy and paste`, `clipboard: cut and paste`, `view/draw: the notes to paste, and the rubber band`, `view/hit: while notes are waiting to be pasted only that` | ✔ `editor/keys: Ctrl/Cmd+X`, `editor/keys: Ctrl/Cmd+C` |
| Paste: menu, Ctrl+V (mouse, flag, playhead) | model | `paste` `pasteBeat` | `clipboard: copy and paste`, `clipboard: Ctrl+V pastes under the mouse, else at the selected flag, else at the playhead` | ✔ `editor/keys: Ctrl/Cmd+V` |
| Undo, redo: 50 snapshots of notes, BPM, GAP, downbeat, START, END, headers, cleanup ranges | model | `undo` `redo` | `history: undo and redo bring back notes, BPM, GAP, downbeat, headers and cleanup ranges`, `history: at most 50 steps` | ✔ `editor/keys: Ctrl/Cmd+Z`, `editor/keys: Ctrl/Cmd+Shift+Z` |

## Duet

| Feature | Kind | Command | Tests | Editor |
|---|---|---|---|---|
| Make a duet, rename the singers, solo again | model, app | `makeDuet` `renameSingers` `makeSolo` `noteCounts` | `duet: making and unmaking` | ✔ `editor/song: makes a duet of a song, both with every note; an empty name is the singer's number`, `editor/song: renames the singers and changes no note`, `editor/song: goes back to the singer who is kept, with what both sing` |
| Switch the singer you edit: D, chips | model | `setActiveSinger` | `select: another singer: their notes and the linked ones stay selected` | ✔ `editor/keys: D` |
| Only their notes can be clicked and changed | model, view | `isEditable` `hitAt` | `select: in a duet only what the active singer sings`, `view/hit: the note drawn on top; in a duet only the active singer's` | ✔ `editor/keys: D` |
| Move to the other singer, link, unlink, only one: menu | model | `moveToSinger` `linkSingers` `unlinkSingers` `onlySinger` `singerActions` | `duet: whose a note is` | ✔ `editor/parts: singers in a duet` |
| New and pasted notes are the active singer's | model | `insertNote` `paste` | `edit: in a duet it is the active singer's`, `clipboard: in a duet the pasted notes are the active singer's` | ✔ |
| Colours, the other singer's notes below | view | `SINGER_COLORS`, `byActiveSinger` (packages/chart) `drawFrame` `arrange` | `view/draw: a duet` | ✔ |

## Grid: BPM, GAP, downbeat, metronome

| Feature | Kind | Command | Tests | Editor |
|---|---|---|---|---|
| BPM field: everything stays at its moment | model | `setBpm` | `timing: BPM` | ✔ `editor/timing: a new one: the notes stay where they sound, and Ctrl+Z brings the old one back` |
| A warning under 200, refused under 100 | model, app | `bpmConcern` | `timing: below 100 refused, below 200 to confirm` | ✔ `editor/timing: a very low one is asked about, too low is refused, nonsense is nothing` |
| Tapper: click or Enter, live BPM, ×1–×8, reset | model, app | `tap` `tappedBpm` `multipliedBpm` `applyTappedBpm` | `timing: the tapper` | ✔ `editor/timing: Enter taps, Space plays, everything else is the window's`, `editor/timing: a multiple of what was tapped becomes the BPM; a low one is asked about and comes back` |
| Tapper: play/pause, jump to GAP, metronome muted meanwhile | app, audio | | | ✔ `editor/timing: the metronome is silent meanwhile` |
| GAP: button or Ctrl+G, then a click on a grid line | model, view | `togglePick` `pick` `setGap` `pointerDown` `settle` `drawFrame` | `timing: GAP`, `timing: picking on the canvas`, `view/gestures: GAP snaps to the grid; the view keeps its moment`, `view/draw: what a click would pick` | ✔ `editor/keys: Ctrl/Cmd+G`, `editor/timing: GAP, START and END` |
| Grid lines; snapping depends on the zoom | model, view | `gridStep` `snapTo` `beatsPerQuarter` `stepOf` `drawFrame` | `timing: the grid on the screen`, `view/viewport: what the pointer snaps to depends on the zoom`, `view/draw: the grid` | ✔ |
| Grid alignment: Shift+B shows the downbeat diamonds, drag one | model, view | `toggleAlign` `alignGrid` `downbeatBeat` `pointerDown` `drawFrame` | `timing: grid alignment`, `view/hit: the downbeat markers, while they are shown: with grid alignment, or the metronome and a downbeat`, `view/gestures: a downbeat marker is dragged freely; let go, the grid and GAP move`, `view/draw: the downbeat markers, while they can be dragged, where they are dragged to` | ✔ `editor/keys: Shift+B` |
| Downbeat: pick it on the canvas | model, view | `pickDownbeat` `togglePick` `pointerDown` `drawFrame` | `timing: a picked beat starts the measures`, `view/draw: what a click would pick` | ✔ `editor/timing: the downbeat; closing its panel cancels the choice and leaves the others` |
| Time signature, speed ×2 ÷2, reset | model | `setMetronome` `metronomeIntervals` `resetDownbeat` | `timing: downbeat and metronome` | ✔ demo |
| `#DOWNBEATOFFSET`, `#METRONOME…` kept in the file | model | `saveRequest` `openChart` | `files: headers: START, END and the downbeat only if they are set`, `files: the downbeat: anchor (0 too), time signature, speed` | ✔ |
| Metronome clicks, accent on the downbeat: 0 | audio | `metronomeIntervals` | | ✔ `editor/parts: the sound's plan: tones where the notes are, clicks on the grid` |
| START: pick, remove, warning after the first note | model, view | `setStart` `firstNoteSec` `startPastFirstNote` `pick` `pointerDown` `drawFrame` | `timing: START and END`, `view/gestures: refused: the mode goes on`, `view/draw: GAP, START, END, flags`, `view/draw: START after the first note is red` | ✔ `editor/timing: GAP, START and END` |
| END: pick (Ctrl+E), remove | model, view | `setEnd` `pick` `pointerDown` `drawFrame` | `timing: START and END`, `view/draw: what a click would pick` | ✔ `editor/timing: GAP, START and END` |
| BPM calibration with beat markers | — | not built: the button is commented out, nobody can reach it | | — |

## Markers, loop, finding places

| Feature | Kind | Command | Tests | Editor |
|---|---|---|---|---|
| Flags: add (M at the playhead, menu), drag, ←/→, delete; kept with the song | model, view, app | `addFlag` `addFlagHere` `moveFlag` `nudgeFlag` `deleteFlag` `flagsJson` `pointerMove` `drawFrame` | `markers: flags`, `files: flags and session notes the app kept; ids never meet`, `view/gestures: a flag; that is no undo step`, `view/draw: GAP, START, END, flags` | ✔ `editor/session: flags and notes the app kept, and hidden tools` |
| Session notes, kept with the song | model, app | `setSessionNotes` `unsaved` | `markers: session notes` | ✔ `editor/session: flags and session notes go to the app, not to the engine` |
| Loop: R, button, Ctrl+drag on the ruler, handles | model, view | `toggleLoop` `setLoop` `moveLoopEdge` `clearLoop` `rangeBeats` `pointerDown` `pointerMove` `drawFrame` | `markers: the loop`, `view/gestures: the loop`, `view/draw: the range: a bar on the ruler with a bracket at each end; the loop in its own colour` | ✔ `editor/keys: R` |
| A range from I to O, kept while the loop is off; Alt+X, Escape or its ✕ clears it | model, view | `markRange` `rangeBeats` `clearLoop` `drawFrame` | `markers: on the marked range, which stays when the loop is off`, `markers: I and O: an end that would come before the other one takes its place alone`, `view/gestures: the ends of a marked range without a loop, on the ruler` | ✔ `editor/keys: O`, `editor/keys: Option+X`, `editor/view.browser: I and O, the range on the ruler and its chip` |
| / plays what is around the selection and goes back | model, audio | `aroundSelection` | `view: what is played around the selection: a second before and after it, inside the song` | ✔ `editor/view: goes over the loop, which is back afterwards`, `editor/view: again it begins anew and still knows the way back; Space stays where it is` |
| Playback goes round in the loop | audio | `loopMs` | | ✔ `editor/clock: in a loop it goes round; from behind it doesn't jump in` |
| `,` `.` to song start, GAP, loop, START, END; with Shift also line breaks, flags, cleanup | model, audio | `nextPlace` | `markers: places` | ✔ |
| ⚠ button: the next problem | model, view, app | `nextProblem` `showSelection` | `markers: the next problem`, `view/viewport: what the arrow keys move stays on the screen` | ✔ `editor/session: the next problem: selected, seen, told, the playhead there` |
| What the engine wasn't sure about in a draft (unsure and over-long lines, singing without notes, other lyrics), marked and on the way of ⚠, until it is said to be fine | model, view, app | `openDoubts` `dismissDoubts` `problemsOf` `drawFrame` `barMarks` `tipAt` | `doubts: in song order with what is wrong in the chart; only a line has a note to select`, `view/draw: a strip over a line the engine wasn't sure about, as far as it is on the screen` | ✔ `editor/doubts: on the way of the next problem, then fine for good` |
| Asking before the engine downloads something for a tool | app | `Downloads` in packages/editor | | ✔ `editor/downloads: a tool asks, downloads and goes on by itself` |
| Problems marked on the canvas and the bottom bar | view | `chartProblems` (packages/chart) `arrange` `drawFrame` `barMarks` | `view/draw: a problem has a red border and a sign; what was found is marked`, `view/bar: what is marked on it` | ✔ |
| Find: Ctrl+F, Enter, Shift+Enter, Escape | model, view, app | `findNotes` `nextMatch` `drawFrame` | `markers: find`, `view/draw: a problem has a red border and a sign; what was found is marked` | ✔ `editor/session: find goes round the matches and brings them to the middle` |
| Jump to 0 and to GAP: buttons | audio | | | ✔ `editor/layout.browser: every control there was can be reached`. Differs: in the ⋯ menu; the buttons beside Play go from note to note |

## Cleanup ranges and recording

| Feature | Kind | Command | Tests | Editor |
|---|---|---|---|---|
| Add: menu on the waveform; inside a loop the loop | model, engine | `addCleanup` | `cleanup: adding` | ✔ `editor/parts: of the waveform and its silenced parts` |
| Drag, resize; arrows, Shift ×4, Ctrl end, Ctrl+Shift start | model, view | `moveCleanup` `nudgeCleanup` `hitAt` `pointerMove` `drawFrame` | `cleanup: moving`, `view/hit: a cleanup range: its ends and its inside, only on the waveform`, `view/gestures: a cleanup range and its ends`, `view/gestures: the view goes along with the end of the range that is ahead`, `view/draw: cleanup ranges: muted, sung again, being recorded; nothing of it without the strip` | ✔ |
| Split, join | model | `splitCleanup` `joinCleanup` `joinable` | `cleanup: splitting and joining` | ✔ `editor/parts: of the waveform and its silenced parts` |
| Delete; empty a recorded one | model, engine | `deleteCleanup` `setRecorded` | `cleanup: deleting, emptying, recording` | ✔ `editor/parts: of the waveform and its silenced parts` |
| The edited vocals always fit the ranges: create, mute, restore, delete | model, engine | `audioEdits` | `cleanup: the edits of the vocals` | ✔ `editor/song: the first part makes them, a moved one is heard and silenced where it has to be, the last one removes them`, `editor/song: if the engine can't write them the chart is saved all the same, and it is tried again`. Differs: sent with the save and not at every step |
| Saved and loaded, old formats too | model | `readCleanup` `storedCleanup` | `cleanup: reading what the engine stored`, `files: cleanup ranges` | ✔ |
| "Cleaned" audio made on save (older way) | engine | `generateCleanedAudio`; not needed when `audioEdits` is sent at once | | — not needed: the edited vocals are always up to date when the chart is saved. Sessions that have the older file play it: `editor/song: sessions from before: what was cut is heard from the older file, recordings leave the vocals as well` |
| Record a range: arm, pre-roll, record, listen, use, retry, discard | audio, app, engine | `editVocal` with `splice`, then `setRecorded` | | ✔ `editor/record: from its menu: the part is looped to practise, the microphone is open`, `editor/record: four seconds before it the song begins, counting down; then the take is there with its words`, `editor/record: used: it takes the part's place in the edited vocals and is heard`, `editor/record: while it records, Space stops and keeps, Escape throws away, and every other key waits`. Differs: undo and redo silence the part and bring the recording back, for recordings of this session; a take that lost sound is refused |
| Recording: microphone, level, gain, overload warning | audio, app | | | ✔ `editor/record: a take with gaps is refused, a microphone pulled out ends it; then it can be sung again`, `editor/record: singing along and recording don't share the microphone` |
| Recording: recognize the words, go on to the AI window | engine, app | `previewRecording` | | ✔ `editor/record: used with notes: the words are in the other panel, which listens to the recording`, `editor/record: words that aren't heard are no reason not to use it` |

## Regenerating a range, vibrato

| Feature | Kind | Command | Tests | Editor |
|---|---|---|---|---|
| Open for a cleanup range or the loop; the loop goes there | model, app | `loopRange` `loopMs` | `markers: in ms, not before the song; and on a range` | ✔ `editor/generate: from the menu of a silenced part: the loop goes there, and the edited vocals are brought up to date first` |
| Window: move, play the range, language, source | app, audio | | | ✔ demo. Differs: a panel at the left that stays there; the full mix can be listened to as well |
| Recognize the words, edit them, hyphenate | engine, app | `previewSegment`, `hyphenateLyrics` | | ✔ `editor/generate: recognized, divided, made into notes: one undo step`, `editor/generate: what goes wrong is told in the panel, and the notes stay`. Differs: the words can be changed or typed, the old window only showed them |
| Make notes of them; they replace those of the range | model, engine | `replaceRange` | `edit: generated notes` | ✔ `editor/generate: recognized, divided, made into notes: one undo step`, `editor/generate: an answer that comes after closing changes nothing` |
| One go: without looking at the words | — | not built: an unused stub in the component, "phase 2" in the docs | | — |
| Vibrato: window with a suggestion, tolerance, preview | engine, app, audio | `suggestVibrato` | | ✔ `editor/generate: none found; another choice clears what was found; not for rap` |
| Vibrato: split the note by pitch | model | `splitByPitch` | `edit: by pitch (the vibrato window)`, `edit: by pitch: every part has a beat, and there are no more parts than beats` | ✔ `editor/generate: the pitches are found and the note is split: one undo step` |
| "Analyze 5 s" and the live words | — | not built: nothing calls it | | — |

## Files

| Feature | Kind | Command | Tests | Editor |
|---|---|---|---|---|
| Open what `/api/editor-data` returns | model, engine | `openChart` | `files: opening`, `roundtrip: the shared charts` | ✔ `editor/roundtrip: opened and saved` |
| Other headers (`#YOUTUBE`, `#COVER`, `#GENRE` …) are kept | model | `openChart` `saveRequest` | `files: notes, headers, START, END and what belongs to the song`, `roundtrip: the shared charts` | ✔ `editor/roundtrip: opened and saved` |
| Save: 800 ms after a change, every 10 s, Ctrl+S, on leaving | model, view, app, engine | `saveRequest` `unsaved` `markSaved` `changeEditor` | `files: saving`, `view/gestures: an answer of the engine isn't lost` | ✔ `editor/session: saving` |
| Reload the last saved | model, app | `openChart` | `files: opening` | ✔ `editor/review: what the engine has replaces the chart; undo begins anew, flags, notes and the place stay`. No button: the component has the function, but nothing calls it; the app can |
| Text view: the whole chart, edit, apply | model, app | `chartText` `applyChartText` | `files: as text`, `roundtrip: the shared charts` | ✔ `editor/session: becomes the chart, is saved at once and undone in one step` |
| Title, artist, language and tags changed in the text are saved by the engine first | model, engine | `applyChartText` | `files: title, artist, language, tags` | ✔ `editor/session: title, artist, language and tags go to the engine before` |
| Draft or done, tags | model, app, engine | `setSong` | `files: title, artist, language, tags` | ✔ `editor/review: is the engine's at once, no edit and no undo step`, `editor/song: one or several, at once in the file; draft isn't one` |
| Song files: folder, artwork, video | app, engine | | | ✔ `editor/song: video and pictures`, `editor/song: that it can't be written is told once`, `editor/preview.browser: loading, playing, paused, ended, closed` and what follows there: a YouTube video is played before it is chosen. Differs: its picture is at the top of the window, not in the list; the address in the field can be played, too; no link to YouTube |
| Backups: list, restore, one made on opening | app, engine | `openChart` after a restore | | ✔ `editor/song: the first before the first change is saved, the next ones after some minutes of changes`, `editor/song: one of now has the changes in it; restoring keeps what was there as another one`. Differs: the automatic one is made before the first save, not on opening |
| USDB's chart offered in place of the generated one | app, engine | `openChart` after it | | ✔ `editor/song: is offered on opening; taking it saves before and begins anew`, `editor/song: can be refused; without an answer nobody is told` |
| Resume: zoom, scroll, playhead, volume, speed, source, switches | app | `createViewport` (takes zoom and waveform height) | | ✔ `editor/session: again: as it was left` |

## Playback and sound

| Feature | Kind | Command | Tests | Editor |
|---|---|---|---|---|
| Play, pause: Space, button; not twice while held | audio | | | ✔ `editor/keys: Space once for each press, also where the web view delivers it twice` |
| Seek: click, ←/→ ±5 s, Shift ±1 s while playing | view, audio | `pointerDown` `showPlayhead` | `view/gestures: on an empty place or with Alt anywhere moves the playhead; selected notes stay selected`, `view/gestures: while the song plays only moves the playhead`, `view/viewport: a jump off the screen brings it to a tenth of the width` | ✔ `editor/keys: ←`, `editor/keys: →` |
| After stop and seek, the sound is where the playhead is (also in files over 10 MB) | audio | | | ✔ `editor/session: a click puts the playhead there, also while it plays` |
| Drag the playhead: grains of sound and MIDI | view, audio | `pointerDown` `pointerMove` (the effects `scrub`, `scrubEnd`) | `view/gestures: is dragged with its sound and let go, inside the song`, `view/gestures: comes to a press on the ruler and goes along with it; while the song plays it only jumps` | ✔ asked for at the right moment; to be heard with the app's sound |
| Speed 0.25 to 1 with the pitch kept | audio | | | ✔ `editor/session: loudness, mute, speed; the tones follow the notes` |
| Source: vocals, edited, full mix | audio, app | | | ✔ `editor/session: mute and solo of the vocals and the music say what the sound host plays`, `editor/session: a song without vocals plays the full mix`. Differs: mute and solo beside the tracks, and the music can be heard alone |
| Volume, mute the vocals | audio | | | ✔ `editor/session: loudness, mute, speed; the tones follow the notes` |
| MIDI tones: 9; in a duet of one singer or both | audio | | | ✔ `editor/session: loudness, mute, speed; the tones follow the notes` |
| Microphone: T, level, gain, choice of device | audio, app | | | ✔ `editor/voices: what belongs to the user is kept for all songs; what isn't ours is ignored`, `editor/voices: no microphone, one that doesn't open, one that is pulled out` |
| Your pitch on the notes, hits, tolerance ±1/2/3 | audio, view | `drawFrame` `sungBlocks` | `view/draw: the microphone: its tolerance, nothing between the notes, not on the other singer's`, `view/sung: what is sung on the notes` | ✔ `editor/voices: the same voice gives the same trail and the same result, and nothing in the song changes`. Differs: the pitch is the one the game would score, smoothed and whole, from the core |
| Sung blocks: show (Shift+T), clear, export | view, app | `drawFrame` draws the tracks it is given; clear and export are the editor's | `view/draw: the microphone: its tolerance, nothing between the notes, not on the other singer's` | ✔ `editor/voices: the notes are hollow and the trail is drawn while it is on; switched off, the trail stays until it is cleared`, `editor/voices: what is sung again takes the place of what was there, also round after round in a loop`. `editor/voices: what was sung is exported with each note and every pitch; the song stays as it is`. Not built: the raw dots, which nothing switched on. The file has no clarity and no recording, since the page has neither |
| Vocal trace: V; show (Shift+V), clear | audio, view, app | `noteFromTrace` uses its frames `drawFrame` `tracedPitchAt` | `view/draw: the voice: hits on the note in any octave, misses where they were sung; what looks the same is one block`, `view/hit: what is sung on a note can be heard, not what is sung between them` | ✔ `editor/voices: the trace is worked out once, drawn in the octave of the notes, and singing along ends it`, `editor/voices: from the edited vocals it goes back to the mix`. Differs: the whole song at once and not while it plays, so there is nothing to clear |
| Pitch line of the whole song, kept by the engine | audio or engine, view | `drawFrame` | `view/draw: the pitch line: what was sung, only on the screen` | ✔ `editor/voices: the pitch line stays on for the next song; what was sung again has its own`. Differs: the core works it out when it is needed, the engine doesn't keep it |
| "MIC" and "VOCAL" badge | app | | | ✔ demo |
| Waveform: 750 peaks a second, height, on/off | audio, view, app | `drawFrame` `notesTop` | `view/draw: the waveform: the loudest peak of each pixel, in between when zoomed in`, `view/viewport: the waveform takes its height from the notes; a note is 9 to 16 pixels high` | ✔ `editor/session: the first time: at GAP, a tenth of the width before it` |

## The view

| Feature | Kind | Command | Tests | Editor |
|---|---|---|---|---|
| Canvas: ruler, grid, notes, lyrics, markers, playhead | view | `drawFrame` | `view/draw: notes`, `view/draw: the ruler`, `view/draw: the playhead with its handle; while it is dragged its time in a bubble that stays on the screen`, `view/draw: a faint line under the mouse, but not while something is dragged or picked`, `view/draw: takes only what is on the screen from a long song` | ✔ |
| Pitches shown: around the notes, two octaves at least | model, view | `pitchRange` `settle` | `view: the pitches to show: around the notes, two octaves at least`, `view/viewport: the pitches of the notes are shown`, `view/gestures: the pitches shown stay the same while dragging and fit the notes after it` | ✔ |
| Zoom: wheel, buttons, slider, Ctrl+= and Ctrl+-; the playhead stays, or the middle without it | view, app | `wheel` `zoomTo` `sliderOf` `zoomOfSlider` | `view/viewport: zooming`, `view/gestures: the wheel: sideways, with Shift too, and zoom around the pointer with Ctrl` | ✔ `editor/view: the slider leaves the playhead where it is on the screen` |
| Whole song and back (Shift+Z), this line, close up | model, view, app | `lineAt` `showWhole` `showSpan` `isWhole` | `view: the line at a beat, or the next one, or the last; in a duet of the active singer`, `view/viewport: the whole song` | ✔ `editor/view: the whole song, and back to where it was, or to where the playhead was put meanwhile`, `editor/view: this line: of the playhead, or of the selected note`, `editor/view.browser: the zoom buttons, with the mouse and with the keys` |
| Strip with the whole song: a window to move, its edges to zoom; loop, playhead, flags, what each singer sings, problems | model, view, app | `scrollRange` `barWindow` `barPartAt` `dragBar` `scrollToBar` `barPlace` `barMarks` `drawBarMarks` `drawBarWindow` | `view: the beats to scroll through`, `view/bar: dragged it moves, as far as the song goes`, `view/bar: an edge dragged zooms, and the other one stays`, `view/bar: the window: darker beside it, and the playhead over all`, `view/bar: a press on the bar brings that place to the middle, as far as the song goes`, `view/bar: what is marked on it` | ✔ `editor/view: the window dragged scrolls and leaves the playhead`, `editor/view.browser: the strip, with the mouse and with the keys` |
| Follow the playhead or stay | view | `follow` | `view/viewport: following the playhead` | ✔ `editor/session: the playhead goes on at once and follows the sound; the view turns the page` |
| A moved note stays on the screen; scrolling at the edges while dragging | view | `showSelection` `scrollAtEdge` | `view/viewport: what the arrow keys move stays on the screen`, `view/viewport: at the edges while dragging: faster further out`, `view/gestures: beyond the edge the view scrolls and the note comes along, also when only that is repeated` | ✔ |
| ←/→ with nothing selected move the playhead a beat, with Shift a second | model, app | `lookUpKey` | `keymap: the arrows` | ✔ `editor/keys: with nothing selected the arrows move the playhead: a beat, with Shift a second` |
| The song's lines under the preview: the one sung is marked and in view, a click goes there, a duet says whose it is | app | | | ✔ `editor/lines: it follows edits at once: the text, and a line that begins elsewhere`, `editor/lyrics.browser: a click takes the playhead to the line, marks it, and gives the keyboard back to the notes`, `editor/lyrics.browser: a duet says whose line it is` |
| The song's own video in the preview, silent and in step with the playhead; without one the background or the cover | app | | | ✔ `editor/video.browser: standing, sought, playing, stopped, at other speeds: within 0.1 s of the playhead`, `editor/video.browser: wound with J and L it goes along; stopped, it is at the place`, `editor/video.browser: what cannot be shown is passed over; with nothing left, and without a video, the ground stays`. The app says where the file is |
| J, K, L wind, stop and play, as in DaVinci Resolve | model, app | `lookUpKey` | `keymap: what the view has to do is left to it` | ✔ `editor/keys: L plays, then winds on twice as fast with every press; K stops there` |
| Menus: note, line break, group, flag, range, waveform, empty place | view, app | `openMenu` `menuTargetAt` | `view/hit: what a menu is for` | ✔ `editor/parts: menus` |
| Title, artist and language in the inspector: saved at once, not undone | app, engine | `setSong` | | ✔ `editor/session: the names alone: at once, one after the other, the language only when it changed`, `editor/inspector.browser: title, artist and language` |
| Toolbar layout: hide tools | app | `EDITOR_TOOLS` (packages/chart) | | ✔ `editor/session: the toolbar's layout is kept for all songs`, `editor/parts: a hidden tool shows while it is in use`. Differs: one row of controls, what belongs to a track beside it, the song's settings in the inspector, the rest in the ⋯ menu: `editor/layout.browser: every control there was can be reached` |
| Help window | app | `KEY_MAP` can fill its list | | ✔ `editor/keys: has every key of the editor, and no other` |
| Every shortcut | model, app | `KEY_MAP` `keyName` `lookUpKey` `runKey` | `keymap: every shortcut of creator/docs/features/shortcuts.md is in the map`, `keymap: the arrows` | ✔ `editor/keys: the document` |
| No editing while playing; windows have their own keys | model | `lookUpKey` | `keymap: while the song plays nothing is edited`, `keymap: windows have keys of their own` | ✔ `editor/keys: a key the editor doesn't know, an input method at work and a field are left alone` |

What is left to check by hand in the app: opens with notes, sound in step with the notes, right position after a seek, autosave and tags.

## Where the editor differs from the earlier one

Besides the rows above:

- Undo, redo, the shortcuts and the tools' layout have buttons in the editor itself; the app has no bar above it for them.
- BPM: the window for a low one leads back to the tapper. GAP, START, END and the downbeat can't be chosen while the song plays, as before, but it
  says so. The downbeat's panel doesn't need the metronome and locks nothing else.
- What is said about a command is short and goes away by itself; in an open window it shows there.
- If the core refuses something or the sound can't be loaded, the rest of the editor works.
- Previous and next song, "done, next song" and "process again": new, if the app offers them.
- A song that was only looked at isn't saved: no file in its folder changes. The only request that writes is USDB's lookup, automatic as before;
  the engine keeps its answer in the session and asks USDB once per song. `test/untouched.test.ts` has the list. Leaving waits for the save; if that fails, it asks.
- Saving that fails is tried again every ten seconds and told once.
- Changed text isn't lost by a press beside the window.
- Space in a button presses it, after a click with the mouse it plays again.
- The first automatic backup is made before the first change is saved, not on opening, so a song that was only looked at gets none. Restoring
  one saves and backs up what was there first.
- The edited vocals are written with the save, in one go for all changes, not at every step of a drag or undo. If that fails the chart is saved
  all the same. "Edited" is played from the new file as soon as it is there.
- Whether the song's folder could be written shows in the window with the song's files; an error is also told once.
- The notes of a passage: the panel is not a window, so the song can be played and the notes be seen; it can't be moved. Words can be typed
  without listening.
- The song's files have no button to the settings: the app's are elsewhere.
- Not built, since nothing called it before either: sending corrections (`saveCorrections`), the notes of the whole song in one go and
  the analysis of five seconds.
- Every text is in the app's 13 languages.
- Singing along: Easy, Medium and Hard are ±3, ±2 and ±1 semitones as before, kept on purpose: it is the chart maker's tool for checking. In
  the game the same names mean 2, 1 and 0.5 and hold where the real game runs.
- The singer's voice and one's own are never shown together, as before; Shift+V shows the trace without its tool being on.

## The documents, item by item

`overview.md`: the sections of the editor, and what else there belongs to it. `test/parity.test.ts` checks that none is missing.

| Item | Editor |
|---|---|
| Full note editing | ✔ |
| Duets | ✔ |
| Golden, rap, golden rap and freestyle notes | ✔ |
| Warnings | ✔ |
| Set START and END | ✔ |
| Find | ✔ |
| Toolbar layout | ✔ Differs: a window instead of a menu, with the app's switches |
| Grid alignment | ✔ |
| GAP adjustment | ✔ |
| BPM tapper | ✔ |
| Inspector | ✔ |
| Text editor | ✔ There is no live preview, and there was none before |
| Session notes | ✔ Differs: saved while typing, not on closing |
| Flag markers | ✔ |
| Custom scrollbar | ✔ |
| Select all | ✔ |
| Undo/Redo | ✔ with buttons |
| Waveform display | ✔ |
| Downbeat alignment | ✔ |
| Metronome | ✔ |
| Extra headers | ✔ |
| Draft or done, and tags | ✔ |
| Context menus | ✔ |
| Sing-along mode | ✔ |
| Pitch tolerance / difficulty | ✔ |
| Pitch line | ✔ |
| Vocal trace | ✔ |
| Mic device selection | ✔ |
| Active mode badge | ✔ |
| MIDI pitch playback | ✔ |
| Vocal mute toggle | ✔ |
| Audio scrub | ✔ |
| Drag pitch preview | ✔ |
| Loop regions | ✔ |
| Playhead scrub | ✔ |
| Smart cursors | ✔ |
| Keyboard shortcuts | ✔ |
| USDB lookup | ✔ |
| Music video | ✔ The page asks, the app plays (`EditorHost.videoPreview`) |
| Audio and artwork | ✔ |

`shortcuts.md`: every row is ticked; `packages/editor/test/keys.test.ts` has a check for each one, in the document's words.
Only ← and → with nothing selected go by a beat or a second while paused, as a frame and a second in DaVinci Resolve. They
seek by 5 s or 1 s while the song plays.

By hand, in the app:

| Item | Editor |
|---|---|
| Play, stop, click to seek, play: the audio matches the position; the same with the arrow keys | ✔ with the fake sound; to be heard with the app's |
| Editor changes update the chart file in the Songs folder | ✔ the engine does it on every save |
| Mark as done and tags update `#TAGS`, and an editor save keeps them | ✔ `editor/review: done: the edits are saved before; without one only the status is written`, `editor/song: one or several, at once in the file; draft isn't one` |
| The editor opens with notes | ✔ |
| Audio plays in sync with notes | to be heard with the app's sound |
| Resume last session | ✔ the song opens as it was left; which one was last is the app's |

## Where the model differs from the earlier editor

The earlier one was wrong here; each has a test for the new behaviour.

**Undo and saving**
- A click without a drag, and a command that changes nothing, are no undo steps and nothing to save.
- A BPM change can be undone. The earlier editor emptied the history, although the snapshots hold BPM and GAP. Flags and the loop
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
- Shift+B shows the downbeat diamonds, also without the metronome and without a downbeat set. It didn't before, although the docs have the shortcut.
- `#GAP:0` and a removed `#END` in the text view count.
- Headers with other characters in their name (`##VIDEO:`) are kept.

**With the pointer** (`packages/editor-view`)
- A press starts a drag after three pixels. Zoomed out, a click could move a note by a beat.
- What is dragged goes by the distance: a flag, a range's end or a loop's end no longer jumps to the pointer when it is
  pressed beside it, and a note pressed near its upper or lower edge no longer changes its pitch.
- The edges of a note are a third of it at most: one narrower than ten pixels couldn't be moved.
- Shift and a drag on the ruler make a loop, as `overview.md` says; Ctrl still does.
- The ruler can be pressed and dragged on: the playhead goes along. The view scrolls when it is dragged beyond the edge.
- Nobody zooms out further than the whole song, which also works for a song of more than half a minute. A notch of the wheel makes it a
  quarter closer or further; it was a pixel a beat, which was hardly anything close up and far too much further out.
- A press on the strip beside its window takes the playhead along. The strip's window replaces the handle for the middle of the view.
- R on a marked range loops that, and the range stays when the loop is off. A loop drawn on the ruler is a marked range too.
- The cursor says what a press does: nothing over the notes while the song plays, and of two notes on each other the one
  on top counts.
- The pitches shown don't change while a note is dragged, only after it.
- While a flag is dragged to the edge the view scrolls too. Beyond the edge it can go on
  without moving the pointer: the app repeats the last movement.
- While GAP, START, END or the downbeat is picked, a click on a cleanup range picks as well.
- A double click on a note leaves it selected (the note at the playhead was selected instead).
- A drag can be taken back with Escape.
- The wheel scrolls with Shift too, if it has only one direction.
- A note's syllable is sung in any octave for the vocal trace and the microphone, worked out when drawing, so a moved note
  has new hits at once.
- Lines of the time signature that fall between two beats (5/4 …) are drawn.

**Cleanup ranges**
- Undo changes the edited vocals too, through `audioEdits` (only the ranges changed). A recording that was deleted doesn't
  come back: only its range does.
- An arrow on a recorded range does nothing (it scrolled).

## As today

- ←/→ with nothing selected move the playhead by a beat (Shift: a second) while paused and by 5 s (1 s) while playing.
- Where DaVinci Resolve has a key for the same thing, it is that one (owner, 2027-01-01): J K L wind, M puts a flag, Ctrl+B splits.
  So joining went to G, the loop to R, singing along to T and the grid's alignment to Shift+B.

To be decided:

- Merging over a line break leaves it inside the note; the ⚠ then shows it.
- Splitting and merging again leaves the `~` in the text (`love~ `).
- The playhead, a flag and the loop's ends can be grabbed at any height, 8 to 10 pixels to both sides, before the notes. So a
  note can't be pressed where the stopped playhead is. Only their handles at the top and the bottom would leave the notes free.
