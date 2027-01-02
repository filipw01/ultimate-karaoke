import { linear } from './slider.ts';

export const PORTS = { min: 1024, max: 65535 } as const;
/** The port somebody typed, null if it is none a program may take. */
export function portOf(text: string): number | null {
  const port = /^\d+$/.test(text.trim()) ? Number(text) : 0;
  return port >= PORTS.min && port <= PORTS.max ? port : null;
}
export const WORDS = ['sofa.hide_0', 'sofa.hide_1', 'sofa.hide_2', 'sofa.hide_3', 'sofa.hide_4', 'sofa.hide_5'] as const;
export const ABOUT = ['sofa.hide_0_about', 'sofa.hide_1_about', 'sofa.hide_2_about', 'sofa.hide_3_about', 'sofa.hide_4_about', 'sofa.hide_5_about'] as const;

export function toggle<T>(values: readonly T[], item: T): T[] {
  return values.includes(item) ? values.filter(v => v !== item) : [...values, item];
}

/** No selection means everyone. Ignore players who left. */
export function choose(chosen: readonly number[], active: number[], id: number) {
  const next = toggle(chosen.filter(n => active.includes(n)), id).sort((a,b) => a-b);
  return next.length === active.length ? [] : next;
}

export const HEIGHTS = [360, 480, 720, 1080] as const;
export const MINUTES = [5, 10, 30, 60] as const;
export const MIC_GAIN = linear({ min: 0, max: 2, step: 0.05, reset: 1 }, v => Math.round(v * 100) + ' %');
export const TOLERANCE = linear({ min: 1, max: 3, step: 1, reset: 3 }, String);
export const MODES = { Loaded: 'sources.only_songs_i_load', Favourites: 'sources.also_all_favourites', All: 'sources.all_usdb_songs' } as const;
export const TOOLS = {
  mic: 'editor.mic',
  vocal: 'editor.vocal_trace',
  pitch: 'editor.pitch_line',
  tap: 'editor.tap',
  start: 'editor.start',
  end: 'editor.end',
  metronome: 'editor.metronome',
  fix: 'editor.fix_spaces',
  txt: 'editor.text',
  notes: 'editor.notes',
  backup: 'editor.backups',
  jump0: 'editor.jump_start',
  jumpGap: 'editor.jump_gap',
  loop: 'editor.loop',
  scrollMode: 'editor.follow',
  speed: 'editor.speed',
  duet: 'editor.duet',
} as const;
