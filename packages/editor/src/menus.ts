/** The context menus as data: what is in them for what was clicked. */
import { BOTH, isDuetChart } from '@uk/chart';
import type { ChartNote, Singer } from '@uk/chart';
import {
  addCleanup, addFlag, cleanupById, deleteFlag, deleteNotes, deleteSelected, insertBreak, insertNote, joinCleanup, joinable,
  linkSingers, loopMs, mergePartner, moveToSinger, msAt, namesOf, noteTypeOf, nudgeBreak, nudgeFlag, onlySinger, paste,
  primaryNote, selectSinger, selectedBreak, selectedNotes, setBreakSinger, setNoteType, setRecorded, singerActions, splitCleanup, splitNote,
  unlinkSingers,
} from '@uk/editor-model';
import type { EditorState, KeyCommand, NoteType } from '@uk/editor-model';
import { formatTime, pitchName } from '@uk/editor-view';
import type { MenuTarget } from '@uk/editor-view';
import type { Passage } from './generate.ts';
import { nameOf } from './notices.ts';
import type { Message } from './texts.ts';

/** What an entry does. */
export type MenuAction =
  | { readonly edit: (editor: EditorState) => EditorState }
  | { readonly command: KeyCommand }
  /** The playhead goes there. */
  | { readonly seekMs: number }
  /** The panel for the notes of a passage, or the one for a note's vibrato. */
  | { readonly regenerate: Passage }
  | { readonly vibrato: number }
  /** The panel to sing a silenced part again. */
  | { readonly record: number };

export interface MenuEntry {
  readonly text: Message;
  readonly action: MenuAction;
  /** Its shortcut, as in the key map. */
  readonly keys?: string;
  /** A few words behind it. */
  readonly hint?: Message;
  readonly disabled?: boolean;
  readonly danger?: boolean;
}

export type MenuPart =
  | { readonly kind: 'entries'; readonly entries: readonly MenuEntry[] }
  | { readonly kind: 'hint'; readonly text: Message }
  /** The field for the syllable, with its pitch, and the switch "end of word". */
  | { readonly kind: 'text'; readonly note: ChartNote }
  | { readonly kind: 'types'; readonly type: NoteType | null };

export interface Menu {
  readonly title: Message | null;
  readonly parts: readonly MenuPart[];
}

export interface MenuContext {
  readonly playheadBeat: number;
  /** The distance of the grid lines at this zoom. */
  readonly step: number;
}

const edit = (change: (editor: EditorState) => EditorState): MenuAction => ({ edit: change });
const entries = (...list: readonly (MenuEntry | false | null)[]): MenuPart[] => {
  const shown = list.filter(entry => !!entry);
  return shown.length ? [{ kind: 'entries', entries: shown }] : [];
};

/** null: what the menu was for is gone. */
export function menuFor(editor: EditorState, target: MenuTarget, context: MenuContext): Menu | null {
  switch (target.on) {
    case 'note': return primaryNote(editor) ? noteMenu(editor, target.beat, context) : null;
    case 'break': return selectedBreak(editor) ? breakMenu(editor, context) : null;
    case 'flag': return flagMenu(editor, target.id, context);
    case 'cleanup': return cleanupMenu(editor, target.id, target.ms);
    case 'waveform': return waveformMenu(editor, target.ms);
    case 'paste': return pasteMenu(editor, target.beat);
    case 'empty': return emptyMenu(editor, target, context);
  }
}

function noteMenu(editor: EditorState, beat: number, { playheadBeat }: MenuContext): Menu {
  const note = primaryNote(editor)!;
  const selected = selectedNotes(editor);
  const one = selected.length === 1;
  const inside = playheadBeat > note.startBeat && playheadBeat < note.startBeat + note.duration;
  const types = new Set(selected.map(noteTypeOf));
  return {
    title: one ? null : { key: 'editor.selected_n', args: [selected.length] },
    parts: [
      ...(one ? [{ kind: 'text', note } as const] : []),
      ...(one ? entries(
        { text: { key: 'editor.play_pitch' }, keys: 'P', action: { command: { do: 'playPitch' } } },
        { text: { key: 'editor.split' }, keys: 'S', action: edit(e => splitNote(e, inside ? playheadBeat : beat)) },
        { text: { key: 'editor.join_previous' }, keys: 'Shift+G', disabled: !mergePartner(editor, -1), action: { command: { do: 'merge', direction: -1 } } },
        { text: { key: 'editor.join_next' }, keys: 'G', disabled: !mergePartner(editor, 1), action: { command: { do: 'merge', direction: 1 } } },
        { text: { key: 'editor.vibrato_open' }, disabled: !!note.isRap || note.duration < 2, action: { vibrato: note.id } },
      ) : []),
      ...(isDuetChart(editor.chart.notes) ? singerParts(editor) : []),
      { kind: 'types', type: types.size === 1 ? [...types][0]! : null },
      ...entries(
        { text: { key: 'editor.cut' }, keys: 'Mod+X', action: { command: { do: 'cut' } } },
        { text: { key: 'editor.copy' }, keys: 'Mod+C', action: { command: { do: 'copy' } } },
      ),
      ...entries({ text: { key: 'editor.delete' }, keys: 'Delete', danger: true, action: edit(deleteNotes) }),
    ],
  };
}

function singerParts(editor: EditorState): MenuPart[] {
  const names = namesOf(editor);
  const actions = singerActions(editor);
  const selectAll: MenuEntry = {
    text: { key: 'editor.select_singer', args: [nameOf(names, editor.activeSinger)] },
    action: edit(e => selectSinger(e, e.activeSinger)),
  };
  if (!actions) return [{ kind: 'hint', text: { key: 'editor.singers_mixed' } }, ...entries(selectAll)];
  if ('moveTo' in actions) {
    const to = nameOf(names, actions.moveTo);
    return entries(
      { text: { key: 'editor.move_to_singer', args: [to] }, action: edit(e => moveToSinger(e, actions.moveTo)) },
      { text: { key: 'editor.link', args: [to] }, hint: { key: 'editor.link_hint' }, action: edit(linkSingers) },
      selectAll,
    );
  }
  const only = (singer: Singer): MenuEntry =>
    ({ text: { key: 'editor.only_singer', args: [nameOf(names, singer)] }, action: edit(e => onlySinger(e, singer)) });
  return entries(
    { text: { key: 'editor.unlink' }, hint: { key: 'editor.unlink_hint' }, action: edit(unlinkSingers) },
    only(1), only(2), selectAll,
  );
}

function breakMenu(editor: EditorState, { step }: MenuContext): Menu {
  const line = selectedBreak(editor)!;
  const names = namesOf(editor);
  const whose: MenuEntry[] = isDuetChart(editor.chart.notes) ? [
    ...(line.singer === BOTH ? [] : [{ text: { key: 'editor.break_both' }, action: edit(e => setBreakSinger(e, BOTH)) } as const]),
    ...([1, 2] as const).filter(singer => singer !== line.singer).map(singer =>
      ({ text: { key: 'editor.only_singer', args: [nameOf(names, singer)] }, action: edit(e => setBreakSinger(e, singer)) }) as const),
  ] : [];
  const owner: Message | null = line.singer == null ? null : line.singer === BOTH ? { key: 'editor.break_both' }
    : { key: 'editor.only_singer', args: [nameOf(names, line.singer)] };
  return {
    title: owner ? { key: 'editor.break_at_of', args: [line.startBeat, owner] } : { key: 'editor.break_at', args: [line.startBeat] },
    parts: [
      ...entries(...whose),
      ...entries(...nudges((e, direction) => nudgeBreak(e, direction, step))),
      ...entries({ text: { key: 'editor.delete' }, keys: 'Delete', danger: true, action: edit(deleteNotes) }),
    ],
  };
}

const nudges = (nudge: (editor: EditorState, direction: 1 | -1) => EditorState): MenuEntry[] => [
  { text: { key: 'editor.nudge_left' }, keys: 'ArrowLeft', action: edit(e => nudge(e, -1)) },
  { text: { key: 'editor.nudge_right' }, keys: 'ArrowRight', action: edit(e => nudge(e, 1)) },
];

function flagMenu(editor: EditorState, id: number, { step }: MenuContext): Menu | null {
  const flag = editor.flags.find(f => f.id === id);
  return flag ? {
    title: { key: 'editor.flag_at', args: [formatTime(flag.timeMs / 1000)] },
    parts: [
      ...entries(...nudges((e, direction) => nudgeFlag(e, id, direction, step))),
      ...entries({ text: { key: 'editor.delete' }, keys: 'Delete', danger: true, action: edit(e => deleteFlag(e, id)) }),
    ],
  } : null;
}

const regenerate = (range: Passage): MenuEntry =>
  ({ text: { key: range.of === 'loop' ? 'editor.regenerate_loop' : 'editor.regenerate_open' }, action: { regenerate: range } });

/** Only where the loop was clicked. */
function regenerateLoop(editor: EditorState, ms: number): MenuEntry | null {
  const loop = loopMs(editor);
  return loop && ms >= loop.startMs && ms <= loop.endMs ? regenerate({ ...loop, of: 'loop' }) : null;
}

const join = (leftId: number): MenuAction => edit(e => joinCleanup(e, leftId));

function cleanupMenu(editor: EditorState, id: number, ms: number): Menu | null {
  const range = cleanupById(editor, id);
  if (!range) return null;
  // Each of these can be joined with the one after it
  const pairs = joinable(editor, { id });
  const previous = pairs.find(r => r.id !== id);
  return {
    title: { key: 'editor.cleanup_at', args: [formatTime(range.startMs / 1000), formatTime(range.endMs / 1000)] },
    parts: [
      ...entries(
        { text: { key: 'editor.cleanup_split' }, action: edit(e => splitCleanup(e, id, ms)) },
        !!previous && { text: { key: 'editor.cleanup_join_previous' }, action: join(previous.id) },
        pairs.some(r => r.id === id) && { text: { key: 'editor.cleanup_join_next' }, action: join(id) },
      ),
      ...entries(
        { text: { key: range.recorded ? 'editor.record_again' : 'editor.record_open' }, action: { record: id } },
        regenerate({ startMs: range.startMs, endMs: range.endMs, of: 'cleanup' }),
      ),
      ...entries(
        range.recorded && { text: { key: 'editor.cleanup_empty' }, action: edit(e => setRecorded(e, id, false)) },
        { text: { key: 'editor.delete' }, keys: 'Delete', danger: true, action: edit(deleteSelected) },
      ),
    ],
  };
}

function waveformMenu(editor: EditorState, ms: number): Menu {
  const [left] = joinable(editor, { ms });
  return {
    title: { key: 'editor.waveform_at', args: [formatTime(ms / 1000)] },
    parts: entries(
      { text: { key: 'editor.cleanup_add' }, action: edit(e => addCleanup(e, ms)) },
      !!left && { text: { key: 'editor.cleanup_join' }, action: join(left.id) },
      regenerateLoop(editor, ms),
      { text: { key: 'editor.seek_here' }, action: { seekMs: Math.max(0, ms) } },
    ),
  };
}

function pasteMenu(editor: EditorState, beat: number): Menu | null {
  const { clipboard } = editor;
  return clipboard ? {
    title: { key: clipboard.mode === 'cut' ? 'editor.cut_n' : 'editor.copied_n', args: [clipboard.notes.length] },
    parts: [
      ...entries({ text: { key: 'editor.paste_here' }, keys: 'Mod+V', action: edit(e => paste(e, beat)) }),
      ...entries({ text: { key: 'editor.cancel' }, keys: 'Escape', action: { command: { do: 'escape' } } }),
    ],
  } : null;
}

function emptyMenu(
  editor: EditorState, { beat, pitch, traced }: Extract<MenuTarget, { on: 'empty' }>, { step }: MenuContext,
): Menu {
  return {
    title: { key: 'editor.place_at', args: [beat, pitchName(pitch)] },
    parts: [
      ...entries(
        traced && { text: { key: 'editor.add_traced', args: [pitchName(traced.pitch)] }, action: edit(e => insertNote(e, traced)) },
        { text: { key: 'editor.add_note' }, keys: 'Shift+N', action: edit(e => insertNote(e, { beat, pitch })) },
        { text: { key: 'editor.add_break' }, action: edit(e => insertBreak(e, beat)) },
        { text: { key: 'editor.add_flag' }, action: edit(e => addFlag(e, beat, step)) },
      ),
      ...entries(
        regenerateLoop(editor, msAt(editor, beat)),
        { text: { key: 'editor.seek_here' }, action: { seekMs: Math.max(0, msAt(editor, beat)) } },
      ),
    ],
  };
}

/** The menu that E opens: at the selected notes, the first of them when there are several. */
export function menuOfSelected(
  editor: EditorState,
): { readonly on: 'note'; readonly id: number; readonly beat: number; readonly pitch: number } | null {
  const note = selectedNotes(editor).length > 1 ? selectedNotes(editor)[0] : primaryNote(editor);
  return note ? { on: 'note', id: note.id, beat: note.startBeat + note.duration / 2, pitch: note.pitch } : null;
}

export const NOTE_TYPES: readonly { readonly type: NoteType; readonly sign: string; readonly name: Message['key'] }[] = [
  { type: 'normal', sign: '♪', name: 'editor.type_normal' },
  { type: 'golden', sign: '★', name: 'editor.type_golden' },
  { type: 'rap', sign: 'R', name: 'editor.type_rap' },
  { type: 'goldenRap', sign: 'G', name: 'editor.type_golden_rap' },
  { type: 'freestyle', sign: 'F', name: 'editor.type_freestyle' },
];

export const setType = (type: NoteType): MenuAction => edit(e => setNoteType(e, type));
