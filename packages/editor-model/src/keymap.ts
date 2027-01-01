/**
 * Every shortcut of the editor as data. The view turns a key press into a name (`keyName`), looks the command up
 * (`lookUpKey`) and gives it to `runKey`; what `runKey` leaves (playing, windows, scrolling) it does itself.
 */
import { other } from '@uk/chart';
import { deleteCleanup, nudgeCleanup } from './cleanup.ts';
import { cancelPaste, copy, cut, paste, pasteBeat } from './clipboard.ts';
import {
  deleteNotes, insertNote, mergeNote, moveBoundary, moveNotes, nudgeBreak, resizeNote, splitNote,
} from './edit.ts';
import { redo, undo } from './history.ts';
import { addFlagHere, clearLoop, deleteFlag, markRange, nudgeFlag, toggleLoop } from './markers.ts';
import { clearSelection, extendSelection, selectAll, selectAtPlayhead, selectNext, setActiveSinger } from './select.ts';
import { change, endOf, isDuetSong, primaryNote, selectedBreak, selectedNotes } from './state.ts';
import type { EditorState, PickMode } from './state.ts';
import { toggleAlign, togglePick } from './timing.ts';

type Direction = 1 | -1;

/** Commands that only change the state: `runKey` runs them. */
export type ModelCommand =
  | { do: 'undo' | 'redo' | 'cut' | 'copy' | 'paste' | 'selectAll' | 'selectAtPlayhead' | 'switchSinger' }
  | { do: 'toggleLoop' | 'clearLoop' | 'markIn' | 'markOut' | 'toggleAlign' | 'escape' | 'delete' | 'split' | 'newNote' | 'addFlag' }
  | { do: 'pickMode'; mode: PickMode }
  | { do: 'move'; beats: number }
  | { do: 'shiftPitch'; semitones: number }
  | { do: 'resize'; edge: 'left' | 'right'; direction: Direction }
  | { do: 'moveBoundary' | 'extendSelection' | 'nudgeFlag' | 'nudgeBreak' | 'selectNext' | 'merge'; direction: Direction }
  /** `steps` grid lines. */
  | { do: 'nudgeCleanup'; what: 'range' | 'start' | 'end'; steps: number };

/** Commands of the view, the audio or the engine. */
export type ViewCommand =
  | { do: 'togglePlayback' | 'playPitch' | 'save' | 'find' | 'openNoteMenu' | 'askSelectAll' }
  | { do: 'toggleMic' | 'toggleMicTrail' | 'toggleVocalTrace' | 'toggleVocalTraceLines' | 'toggleMidi' | 'toggleMetronome' }
  /** "Around": what is selected, with a little before and after it. "Whole": the whole song on the screen, and back. */
  | { do: 'playAround' | 'zoomWhole' | 'zoomIn' | 'zoomOut' }
  | { do: 'seek'; seconds: number }
  /** The playhead by whole beats. */
  | { do: 'step'; beats: number }
  /** J and L: backwards or on, faster with every press. K stops. */
  | { do: 'shuttle'; direction: Direction | 0 }
  /** To the place `nextPlace` gives. */
  | { do: 'goToPlace'; direction: Direction; all: boolean }
  | { do: 'nextMatch'; direction: Direction }
  /** What a press on a note does: `blade` splits it there. */
  | { do: 'useTool'; tool: EditTool }
  | { do: 'toggleSnapping' | 'writeLyric' }
  /** In the field on a note: to the next or previous syllable. */
  | { do: 'goToLyric'; direction: Direction }
  | { do: 'tap' | 'stopRecording' | 'rearmRecording' | 'apply' | 'close' };

export type EditTool = 'select' | 'blade';

export type KeyCommand = ModelCommand | ViewCommand;

/** Where keys have a meaning of their own: the canvas, or a window that has the keyboard. */
export type KeyPlace =
  | 'editor' | 'tapper' | 'find' | 'noteMenuText' | 'lyric' | 'selectAll' | 'vibrato' | 'recordingPreroll' | 'recording';

/** What is selected. `note`: exactly one. */
export type KeySelection = 'cleanup' | 'flag' | 'break' | 'note' | 'notes' | 'none';

export interface KeyBinding {
  /** Modifiers first, in this order: Mod (Ctrl, on a Mac Cmd), Alt, Shift. */
  readonly keys: readonly string[];
  readonly command: KeyCommand;
  readonly place?: KeyPlace;
  /** Only with one of these selected; without it always. */
  readonly with?: readonly KeySelection[];
  readonly duet?: boolean;
  /** Also while the song plays, or only then. Without it only while it doesn't. */
  readonly playing?: 'too' | 'only';
  /** For the list of shortcuts. */
  readonly group: 'playback' | 'navigation' | 'selection' | 'editing' | 'cleanup' | 'clipboard' | 'tools' | 'windows';
}

const NOTES = ['note', 'notes'] as const;

type Rest = Omit<KeyBinding, 'keys' | 'command'>;

/** One binding for the left arrow and one for the right. */
function arrows(modifiers: string, command: (direction: Direction) => KeyCommand, rest: Rest): KeyBinding[] {
  return [
    { keys: [`${modifiers}ArrowLeft`], command: command(-1), ...rest },
    { keys: [`${modifiers}ArrowRight`], command: command(1), ...rest },
  ];
}

function pitchKeys(modifiers: readonly string[], semitones: number): KeyBinding[] {
  const rest: Rest = { with: NOTES, group: 'editing' };
  return [
    { keys: modifiers.map(m => `${m}ArrowUp`), command: { do: 'shiftPitch', semitones }, ...rest },
    { keys: modifiers.map(m => `${m}ArrowDown`), command: { do: 'shiftPitch', semitones: -semitones }, ...rest },
  ];
}

const inWindow = (place: KeyPlace, keys: string[], command: ViewCommand): KeyBinding =>
  ({ keys, command, place, playing: 'too', group: 'windows' });

/** The first one that fits counts. Where DaVinci Resolve has a key for the same thing, it is that one. */
export const KEY_MAP: readonly KeyBinding[] = [
  // Playback
  { keys: ['Space'], command: { do: 'togglePlayback' }, playing: 'too', group: 'playback' },
  { keys: ['J'], command: { do: 'shuttle', direction: -1 }, playing: 'too', group: 'playback' },
  { keys: ['K'], command: { do: 'shuttle', direction: 0 }, playing: 'too', group: 'playback' },
  { keys: ['L'], command: { do: 'shuttle', direction: 1 }, playing: 'too', group: 'playback' },
  { keys: ['R', 'Mod+/'], command: { do: 'toggleLoop' }, playing: 'too', group: 'playback' },
  { keys: ['I'], command: { do: 'markIn' }, playing: 'too', group: 'playback' },
  { keys: ['O'], command: { do: 'markOut' }, playing: 'too', group: 'playback' },
  { keys: ['Alt+X'], command: { do: 'clearLoop' }, playing: 'too', group: 'playback' },
  { keys: ['/'], command: { do: 'playAround' }, playing: 'too', group: 'playback' },
  { keys: ['T'], command: { do: 'toggleMic' }, playing: 'too', group: 'playback' },
  { keys: ['Shift+T'], command: { do: 'toggleMicTrail' }, playing: 'too', group: 'playback' },
  { keys: ['V'], command: { do: 'toggleVocalTrace' }, playing: 'too', group: 'playback' },
  { keys: ['Shift+V'], command: { do: 'toggleVocalTraceLines' }, playing: 'too', group: 'playback' },
  { keys: ['9'], command: { do: 'toggleMidi' }, group: 'playback' },
  { keys: ['0'], command: { do: 'toggleMetronome' }, group: 'playback' },
  ...arrows('', d => ({ do: 'seek', seconds: d * 5 }), { playing: 'only', group: 'playback' }),
  ...arrows('Shift+', d => ({ do: 'seek', seconds: d }), { playing: 'only', group: 'playback' }),
  { keys: ['Escape'], command: { do: 'clearLoop' }, playing: 'only', group: 'playback' },

  // Going places
  { keys: ['Comma'], command: { do: 'goToPlace', direction: -1, all: false }, playing: 'too', group: 'navigation' },
  { keys: ['Period'], command: { do: 'goToPlace', direction: 1, all: false }, playing: 'too', group: 'navigation' },
  { keys: ['Shift+Comma'], command: { do: 'goToPlace', direction: -1, all: true }, playing: 'too', group: 'navigation' },
  { keys: ['Shift+Period'], command: { do: 'goToPlace', direction: 1, all: true }, playing: 'too', group: 'navigation' },
  { keys: ['Y'], command: { do: 'selectAtPlayhead' }, playing: 'too', group: 'navigation' },
  { keys: ['Mod+F'], command: { do: 'find' }, playing: 'too', group: 'navigation' },
  { keys: ['Shift+Z'], command: { do: 'zoomWhole' }, playing: 'too', group: 'navigation' },
  { keys: ['Mod+=', 'Mod++', 'Mod+Shift++'], command: { do: 'zoomIn' }, playing: 'too', group: 'navigation' },
  { keys: ['Mod+-'], command: { do: 'zoomOut' }, playing: 'too', group: 'navigation' },
  ...arrows('', d => ({ do: 'step', beats: d }), { with: ['none'], group: 'navigation' }),
  ...arrows('Shift+', d => ({ do: 'seek', seconds: d }), { with: ['none'], group: 'navigation' }),

  // Selecting
  { keys: ['Mod+A'], command: { do: 'askSelectAll' }, duet: true, group: 'selection' },
  { keys: ['Mod+A'], command: { do: 'selectAll' }, duet: false, group: 'selection' },
  { keys: ['Tab'], command: { do: 'selectNext', direction: 1 }, with: ['note'], group: 'selection' },
  { keys: ['Shift+Tab'], command: { do: 'selectNext', direction: -1 }, with: ['note'], group: 'selection' },
  ...arrows('Alt+', direction => ({ do: 'extendSelection', direction }), { with: NOTES, group: 'selection' }),
  { keys: ['D', 'Shift+D'], command: { do: 'switchSinger' }, duet: true, group: 'selection' },
  { keys: ['Escape'], command: { do: 'escape' }, group: 'selection' },

  // Notes, line breaks, flags
  ...arrows('', d => ({ do: 'move', beats: d }), { with: NOTES, group: 'editing' }),
  ...arrows('Shift+', d => ({ do: 'move', beats: d * 4 }), { with: NOTES, group: 'editing' }),
  ...pitchKeys([''], 1),
  ...pitchKeys(['Shift+', 'Mod+', 'Mod+Shift+'], 12),
  ...arrows('Mod+', direction => ({ do: 'resize', edge: 'right', direction }), { with: ['note'], group: 'editing' }),
  ...arrows('Mod+Shift+', direction => ({ do: 'resize', edge: 'left', direction }), { with: ['note'], group: 'editing' }),
  ...arrows('Alt+Shift+', direction => ({ do: 'moveBoundary', direction }), { with: ['notes'], group: 'editing' }),
  ...['', 'Shift+'].flatMap(shift => [
    ...arrows(shift, direction => ({ do: 'nudgeBreak', direction }), { with: ['break'], group: 'editing' }),
    ...arrows(shift, direction => ({ do: 'nudgeFlag', direction }), { with: ['flag'], group: 'editing' }),
  ]),
  { keys: ['Delete', 'Backspace'], command: { do: 'delete' }, with: ['note', 'notes', 'break', 'flag', 'cleanup'], group: 'editing' },
  { keys: ['E', 'Shift+E'], command: { do: 'openNoteMenu' }, with: NOTES, group: 'editing' },
  { keys: ['S', 'Mod+B'], command: { do: 'split' }, with: NOTES, group: 'editing' },
  { keys: ['G'], command: { do: 'merge', direction: 1 }, with: NOTES, group: 'editing' },
  { keys: ['Shift+G'], command: { do: 'merge', direction: -1 }, with: NOTES, group: 'editing' },
  { keys: ['P', 'Shift+P'], command: { do: 'playPitch' }, with: NOTES, group: 'editing' },
  { keys: ['Enter'], command: { do: 'writeLyric' }, with: NOTES, group: 'editing' },
  { keys: ['Shift+N'], command: { do: 'newNote' }, group: 'editing' },
  { keys: ['M'], command: { do: 'addFlag' }, playing: 'too', group: 'editing' },

  // Cleanup ranges
  ...arrows('', d => ({ do: 'nudgeCleanup', what: 'range', steps: d }), { with: ['cleanup'], group: 'cleanup' }),
  ...arrows('Shift+', d => ({ do: 'nudgeCleanup', what: 'range', steps: d * 4 }), { with: ['cleanup'], group: 'cleanup' }),
  ...arrows('Mod+', d => ({ do: 'nudgeCleanup', what: 'end', steps: d }), { with: ['cleanup'], group: 'cleanup' }),
  ...arrows('Mod+Shift+', d => ({ do: 'nudgeCleanup', what: 'start', steps: d }), { with: ['cleanup'], group: 'cleanup' }),

  // Clipboard, undo, saving
  { keys: ['Mod+X'], command: { do: 'cut' }, group: 'clipboard' },
  { keys: ['Mod+C'], command: { do: 'copy' }, group: 'clipboard' },
  { keys: ['Mod+V'], command: { do: 'paste' }, group: 'clipboard' },
  { keys: ['Mod+Z'], command: { do: 'undo' }, group: 'clipboard' },
  { keys: ['Mod+Shift+Z'], command: { do: 'redo' }, group: 'clipboard' },
  { keys: ['Mod+S'], command: { do: 'save' }, playing: 'too', group: 'clipboard' },

  // What the pointer does
  { keys: ['A'], command: { do: 'useTool', tool: 'select' }, playing: 'too', group: 'tools' },
  { keys: ['B'], command: { do: 'useTool', tool: 'blade' }, playing: 'too', group: 'tools' },
  { keys: ['N'], command: { do: 'toggleSnapping' }, playing: 'too', group: 'tools' },

  // Picking on the canvas
  { keys: ['Mod+G'], command: { do: 'pickMode', mode: 'gap' }, group: 'tools' },
  { keys: ['Mod+E'], command: { do: 'pickMode', mode: 'end' }, group: 'tools' },
  { keys: ['Shift+B'], command: { do: 'toggleAlign' }, group: 'tools' },

  // Windows
  inWindow('tapper', ['Enter'], { do: 'tap' }),
  inWindow('tapper', ['Escape'], { do: 'close' }),
  inWindow('find', ['Enter'], { do: 'nextMatch', direction: 1 }),
  inWindow('find', ['Shift+Enter'], { do: 'nextMatch', direction: -1 }),
  inWindow('find', ['Escape'], { do: 'close' }),
  inWindow('noteMenuText', ['Enter', 'Escape'], { do: 'close' }),
  inWindow('lyric', ['Enter'], { do: 'apply' }),
  inWindow('lyric', ['Tab'], { do: 'goToLyric', direction: 1 }),
  inWindow('lyric', ['Shift+Tab'], { do: 'goToLyric', direction: -1 }),
  inWindow('lyric', ['Escape'], { do: 'close' }),
  inWindow('selectAll', ['Enter'], { do: 'apply' }),
  inWindow('selectAll', ['Escape'], { do: 'close' }),
  inWindow('vibrato', ['Escape'], { do: 'close' }),
  inWindow('recordingPreroll', ['Space', 'Escape'], { do: 'rearmRecording' }),
  inWindow('recording', ['Space'], { do: 'stopRecording' }),
  inWindow('recording', ['Escape'], { do: 'rearmRecording' }),
];

// ──── Looking a key up ────

/** What of a KeyboardEvent counts. */
export interface KeyPress {
  key: string;
  code: string;
  ctrlKey: boolean;
  metaKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
}

/** Keys named by their place on the keyboard; letters and digits are named by what they type. */
const BY_CODE = /^(Arrow(Left|Right|Up|Down)|Space|Tab|Enter|Escape|Delete|Backspace|Comma|Period)$/;

/** "Mod+Shift+Z". */
export function keyName({ key, code, ctrlKey, metaKey, altKey, shiftKey }: KeyPress): string {
  // With ⌥ a Mac types a sign in place of the letter
  const signed = altKey && /^Key[A-Z]$/.test(code) && !/^[a-z]$/i.test(key);
  const name = BY_CODE.test(code) ? code : signed ? code.slice(3) : key.length === 1 ? key.toUpperCase() : key;
  return `${ctrlKey || metaKey ? 'Mod+' : ''}${altKey ? 'Alt+' : ''}${shiftKey ? 'Shift+' : ''}${name}`;
}

export function keySelection(state: EditorState): KeySelection {
  const { selection } = state;
  if (selection.kind !== 'notes') return selection.kind;
  if (selectedNotes(state).length > 1) return 'notes';
  return selectedBreak(state) ? 'break' : 'note';
}

/**
 * The command of a key, null if it has none here. Don't ask while the user types in a field (those of `KeyPlace` have their
 * own keys), and ask once while Space is held.
 */
export function lookUpKey(
  state: EditorState, keys: string, { playing, place = 'editor' }: { playing: boolean; place?: KeyPlace },
): KeyCommand | null {
  const selected = keySelection(state);
  const duet = isDuetSong(state);
  const binding = KEY_MAP.find(b => b.keys.includes(keys) && (b.place ?? 'editor') === place
    && (playing ? b.playing !== undefined : b.playing !== 'only')
    && (!b.with || b.with.includes(selected)) && (b.duet === undefined || b.duet === duet));
  return binding?.command ?? null;
}

// ──── Running it ────

/** What the model can't know. */
export interface KeyContext {
  playheadBeat: number;
  /** Where the mouse is on the canvas; null outside. */
  hover: { beat: number; pitch: number } | null;
  /** `gridStep` at the current zoom. */
  step: number;
  /** The beats on the screen. */
  visible: { from: number; to: number };
}

/** The state after a command; null for one the view has to do. */
export function runKey(state: EditorState, command: KeyCommand, context: KeyContext): EditorState | null {
  const { playheadBeat, hover, step, visible } = context;
  const { selection } = state;
  switch (command.do) {
    case 'undo': return undo(state);
    case 'redo': return redo(state);
    case 'cut': return cut(state);
    case 'copy': return copy(state);
    case 'paste': return paste(state, pasteBeat(state, hover?.beat ?? null, playheadBeat));
    case 'selectAll': return selectAll(state);
    case 'selectAtPlayhead': return selectAtPlayhead(state, playheadBeat);
    case 'selectNext': return selectNext(state, command.direction);
    case 'extendSelection': return extendSelection(state, command.direction);
    case 'switchSinger': return setActiveSinger(state, other(state.activeSinger));
    case 'toggleLoop': return toggleLoop(state, playheadBeat, visible);
    case 'clearLoop': return clearLoop(state);
    case 'markIn': return markRange(state, 'in', playheadBeat);
    case 'markOut': return markRange(state, 'out', playheadBeat);
    case 'escape': return escape(state);
    case 'delete': return deleteSelected(state);
    case 'pickMode': return togglePick(state, command.mode);
    case 'toggleAlign': return toggleAlign(state);
    case 'move': return moveNotes(state, { beats: command.beats });
    case 'shiftPitch': return moveNotes(state, { pitch: command.semitones });
    case 'resize': return resizeNote(state, command.edge, command.direction);
    case 'moveBoundary': return moveBoundary(state, command.direction);
    case 'nudgeFlag': return selection.kind === 'flag' ? nudgeFlag(state, selection.id, command.direction, step) : state;
    case 'nudgeBreak': return nudgeBreak(state, command.direction, step);
    case 'nudgeCleanup': return nudgeCleanup(state, command.what, command.steps * step);
    case 'merge': return mergeNote(state, command.direction);
    case 'split': return splitAtPlayhead(state, playheadBeat);
    case 'addFlag': return addFlagHere(state, playheadBeat);
    case 'newNote': return hover ? insertNote(state, hover) : state;
    default: return null;
  }
}

/** S: where the playhead is if that is inside the note, else in the middle. */
function splitAtPlayhead(state: EditorState, playheadBeat: number): EditorState {
  const note = primaryNote(state);
  const inside = note && playheadBeat > note.startBeat && playheadBeat < endOf(note);
  return inside ? splitNote(state, playheadBeat) : splitNote(state);
}

/** Delete: what is selected. */
export function deleteSelected(state: EditorState): EditorState {
  const { selection } = state;
  if (selection.kind === 'flag') return deleteFlag(state, selection.id);
  if (selection.kind === 'cleanup') return deleteCleanup(state, selection.id);
  return deleteNotes(state);
}

/** Escape: the first of these that is there ends. The view closes an open menu before. */
export function escape(state: EditorState): EditorState {
  if (state.pickMode) return change(state, { pickMode: null });
  if (state.aligning) return toggleAlign(state);
  if (state.clipboard) return cancelPaste(state);
  return state.selection.kind === 'none' ? clearLoop(state) : clearSelection(state);
}
