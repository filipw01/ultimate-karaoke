import type { Meter } from './audio-host.ts';

const NAMES = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];
export const NO_NOTE = '—';

/** "A4  440 Hz": middle C is C4. */
export function noteText({ midiNote, frequencyHz }: Pick<Meter, 'midiNote' | 'frequencyHz'>): string {
  if (midiNote === null) return NO_NOTE;
  const midi = Math.round(midiNote);
  return `${NAMES[((midi % 12) + 12) % 12]}${Math.floor(midi / 12) - 1}${frequencyHz === null ? '' : `  ${Math.round(frequencyHz)} Hz`}`;
}
