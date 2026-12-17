/** The list of shortcuts in the help window. `test/keys.test.ts` checks that it has every key of the model's `KEY_MAP`. */
import type { TextKey } from './texts.ts';

export interface HelpRow {
  /** As in `KEY_MAP`; or what the mouse does, as a text. */
  readonly keys: readonly string[];
  readonly mouse?: TextKey;
  readonly text: TextKey;
}

export interface HelpGroup {
  readonly title: TextKey;
  readonly rows: readonly HelpRow[];
}

const row = (text: TextKey, ...keys: string[]): HelpRow => ({ keys, text });
const mouse = (text: TextKey, gesture: TextKey, ...keys: string[]): HelpRow => ({ keys, mouse: gesture, text });
const sideways = (modifiers = ''): [string, string] => [`${modifiers}ArrowLeft`, `${modifiers}ArrowRight`];

export const HELP: readonly HelpGroup[] = [
  { title: 'editor.tools_playback', rows: [
    row('editor.help_play', 'Space'),
    row('editor.help_seek5', ...sideways()),
    row('editor.help_seek1', ...sideways('Shift+')),
    row('editor.loop', 'L'),
    mouse('editor.help_loop_drag', 'editor.mouse_ruler', 'Shift+'),
    row('editor.tones', '9'),
    row('editor.metronome', '0'),
    row('editor.mic', 'M'),
    row('editor.help_mic_trail', 'Shift+M'),
    row('editor.vocal_trace', 'V'),
    row('editor.help_trace_show', 'Shift+V'),
  ] },
  { title: 'editor.help_places', rows: [
    mouse('editor.help_scroll', 'editor.mouse_wheel'),
    mouse('editor.help_zoom', 'editor.mouse_wheel', 'Mod+'),
    row('editor.help_place', 'Comma', 'Period'),
    row('editor.help_place_all', 'Shift+Comma', 'Shift+Period'),
    row('editor.find', 'Mod+F'),
  ] },
  { title: 'editor.help_select', rows: [
    mouse('editor.help_select_one', 'editor.mouse_click'),
    mouse('editor.help_select_more', 'editor.mouse_click', 'Mod+'),
    mouse('editor.help_select_box', 'editor.mouse_drag', 'Mod+'),
    row('editor.select_all', 'Mod+A'),
    row('editor.help_select_next', 'Tab', 'Shift+Tab'),
    row('editor.help_select_touching', ...sideways('Alt+')),
    row('editor.help_select_playhead', 'Y'),
    row('editor.help_singer', 'D'),
    row('editor.help_escape', 'Escape'),
  ] },
  { title: 'editor.help_edit', rows: [
    mouse('editor.help_move', 'editor.mouse_drag'),
    mouse('editor.help_move_sideways', 'editor.mouse_drag', 'Shift+'),
    row('editor.help_move1', ...sideways()),
    row('editor.help_move4', ...sideways('Shift+')),
    row('editor.help_pitch', 'ArrowUp', 'ArrowDown'),
    row('editor.help_octave', 'Shift+ArrowUp', 'Shift+ArrowDown'),
    row('editor.help_right_edge', ...sideways('Mod+')),
    row('editor.help_left_edge', ...sideways('Mod+Shift+')),
    row('editor.help_boundary', ...sideways('Alt+Shift+')),
    row('editor.help_new_note', 'N'),
    row('editor.help_write', 'E'),
    row('editor.split', 'S'),
    row('editor.join_next', 'J'),
    row('editor.join_previous', 'Shift+J'),
    row('editor.play_pitch', 'P'),
    row('editor.delete', 'Delete', 'Backspace'),
  ] },
  { title: 'editor.help_tools', rows: [
    row('editor.cut', 'Mod+X'),
    row('editor.copy', 'Mod+C'),
    row('editor.help_paste', 'Mod+V'),
    row('editor.undo', 'Mod+Z'),
    row('editor.redo', 'Mod+Shift+Z'),
    row('editor.save', 'Mod+S'),
    row('editor.help_gap', 'Mod+G'),
    row('editor.help_end', 'Mod+E'),
    row('editor.help_align', 'Mod+B'),
  ] },
];

/** What the colours mean. `look`: the class of the sample. */
export const LEGEND: readonly { readonly look: string; readonly text: TextKey }[] = [
  { look: 'normal', text: 'editor.type_normal' },
  { look: 'golden', text: 'editor.type_golden' },
  { look: 'rap', text: 'editor.type_rap' },
  { look: 'golden-rap', text: 'editor.type_golden_rap' },
  { look: 'freestyle', text: 'editor.type_freestyle' },
  { look: 'problem', text: 'editor.legend_problem' },
  { look: 'selected', text: 'editor.legend_selected' },
  { look: 'break', text: 'editor.legend_break' },
  { look: 'flag', text: 'editor.legend_flag' },
  { look: 'joined', text: 'editor.legend_joined' },
  { look: 'cleanup', text: 'editor.legend_cleanup' },
];

// ──── Keys as words ────

const NAMES: Readonly<Record<string, TextKey>> = {
  Shift: 'editor.key_shift', Space: 'editor.key_space', Enter: 'editor.key_enter', Delete: 'editor.key_delete',
};
const SIGNS: Readonly<Record<string, string>> = {
  ArrowLeft: '←', ArrowRight: '→', ArrowUp: '↑', ArrowDown: '↓', Comma: ',', Period: '.', Escape: 'Esc', Backspace: '⌫', Tab: 'Tab',
};

/** "Mod+Shift+ArrowLeft" as "Ctrl+Shift+←", on a Mac "⌘⇧←". */
export function keyLabel(keys: string, text: (key: TextKey) => string, mac: boolean): string {
  const parts = keys.split('+').filter(Boolean).map(part => {
    if (part === 'Mod') return mac ? '⌘' : text('editor.key_ctrl');
    if (mac && part === 'Shift') return '⇧';
    if (part === 'Alt') return mac ? '⌥' : 'Alt';
    const name = NAMES[part];
    return name ? text(name) : SIGNS[part] ?? part;
  });
  return parts.join(mac ? '' : '+');
}
