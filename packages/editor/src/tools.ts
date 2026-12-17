/** Which of the toolbar's controls are shown. Hiding one only removes it: its keys go on working, and while it is in use it
 * shows anyway. */
import { isDuetChart } from '@uk/chart';
import type { EditorToolId } from '@uk/chart';
import { startPastFirstNote } from '@uk/editor-model';
import type { EditorState } from '@uk/editor-model';
import type { TextKey } from './texts.ts';

export interface ToolGroup {
  readonly title: TextKey;
  readonly tools: readonly { readonly id: EditorToolId; readonly name: TextKey }[];
}

/** As `EDITOR_TOOLS` of packages/chart, with texts. */
export const TOOL_GROUPS: readonly ToolGroup[] = [
  { title: 'editor.tools_pitch', tools: [
    { id: 'mic', name: 'editor.mic' }, { id: 'vocal', name: 'editor.vocal_trace' }, { id: 'pitch', name: 'editor.pitch_line' },
  ] },
  { title: 'editor.tools_timing', tools: [
    { id: 'tap', name: 'editor.tap' }, { id: 'start', name: 'editor.start' }, { id: 'end', name: 'editor.end' },
    { id: 'metronome', name: 'editor.metronome' },
  ] },
  { title: 'editor.tools_files', tools: [
    { id: 'fix', name: 'editor.fix_spaces' }, { id: 'txt', name: 'editor.text' }, { id: 'notes', name: 'editor.notes' },
    { id: 'backup', name: 'editor.backups' },
  ] },
  { title: 'editor.tools_playback', tools: [
    { id: 'jump0', name: 'editor.jump_start' }, { id: 'jumpGap', name: 'editor.jump_gap' }, { id: 'loop', name: 'editor.loop' },
    { id: 'scrollMode', name: 'editor.follow' }, { id: 'speed', name: 'editor.speed' },
  ] },
  { title: 'editor.duet', tools: [{ id: 'duet', name: 'editor.duet' }] },
];

export interface ToolUse {
  readonly editor: EditorState;
  readonly metronome: boolean;
  readonly speed: number;
  readonly singing: boolean;
  readonly hasSung: boolean;
  readonly tracing: boolean;
  readonly traceShown: boolean;
  readonly pitchLine: boolean;
}

export function isToolShown(id: EditorToolId, hidden: ReadonlySet<EditorToolId>, use: ToolUse): boolean {
  return !hidden.has(id) || isInUse(id, use);
}

function isInUse(id: EditorToolId, { editor, metronome, speed, singing, hasSung, tracing, traceShown, pitchLine }: ToolUse): boolean {
  switch (id) {
    case 'loop': return editor.loop !== null;
    case 'metronome': return metronome;
    case 'speed': return speed !== 1;
    case 'start': return startPastFirstNote(editor);
    case 'mic': return singing || hasSung;
    case 'vocal': return tracing || traceShown;
    case 'pitch': return pitchLine;
    case 'duet': return isDuetChart(editor.chart.notes);
    default: return false;
  }
}
