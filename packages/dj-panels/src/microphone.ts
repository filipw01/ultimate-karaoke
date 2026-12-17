/** What the cards of the Audio Input panel say and ask for. */
import type { DjMicView, Meter, Mic, MicOption } from './audio-host.ts';
import type { FaderRange } from './fader.ts';
import type { TextKey } from './texts.ts';

export const INPUT_GAIN: FaderRange = { min: -40, max: 20, reset: -2, step: 0.5 };
export const GATE: FaderRange = { min: -70, max: -20, reset: -50, step: 1 };
/** Of a microphone on the speakers. */
export const MIX: FaderRange = { min: 0, max: 1, reset: 0.8, step: 0.01 };

/** "+3.5 dB", "-2 dB", "0 dB". */
export const gainText = (db: number): string => `${db > 0 ? '+' : ''}${Number(db.toFixed(1))} dB`;
export const gateText = (db: number): string => `${Math.round(db)} dB`;
export const percentText = (part: number): string => `${Math.round(part * 100)} %`;
export const msText = (ms: number): string => `${Math.round(ms)} ms`;

const NAMES = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];
export const NO_NOTE = '—';

/** "A4  440 Hz": middle C is C4. */
export function noteText({ midiNote, frequencyHz }: Pick<Meter, 'midiNote' | 'frequencyHz'>): string {
  if (midiNote === null) return NO_NOTE;
  const midi = Math.round(midiNote);
  return `${NAMES[((midi % 12) + 12) % 12]}${Math.floor(midi / 12) - 1}${frequencyHz === null ? '' : `  ${Math.round(frequencyHz)} Hz`}`;
}

/** What the speakers get of it: 0 to 1. */
export const mixLevel = ({ gated, level }: Pick<Meter, 'gated' | 'level'>, mix: number): number => (gated ? 0 : Math.min(1, level * mix));

/** A microphone as the value of a list entry; "" is none. */
export const micKey = (mic: Mic | null): string => (mic ? `${mic.side}|${mic.deviceId}` : '');
export const micOf = (key: string, options: readonly MicOption[]): Mic | null => options.find(option => micKey(option.mic) === key)?.mic ?? null;

/** Why the DJ's microphone cannot be tested now, or what its test does. */
export function djMicTip({ mic, connecting, on, canTurnOn }: DjMicView): TextKey {
  if (!mic) return 'dj_mic.choose_first';
  if (connecting) return 'dj_mic.connecting';
  return on || canTurnOn ? 'dj_mic.test_tip' : 'dj_mic.off_during_song';
}

/**
 * Which microphones are tested. Opening one can take seconds, and all of them are told at once, so a second press in that time must not
 * forget the first.
 */
export class MicTests {
  readonly #test: (playerIds: readonly number[]) => Promise<void>;
  readonly #changed: () => void;
  #wanted: readonly number[] | null = null;
  #asked = 0;

  constructor(test: (playerIds: readonly number[]) => Promise<void>, changed: () => void) {
    this.#test = test;
    this.#changed = changed;
  }

  /** `open`: the ones that are open by the core's view. */
  isOn(playerId: number, open: readonly number[]): boolean {
    return (this.#wanted ?? open).includes(playerId);
  }

  async toggle(playerId: number, open: readonly number[]): Promise<void> {
    const now = this.#wanted ?? open;
    this.#wanted = now.includes(playerId) ? now.filter(id => id !== playerId) : [...now, playerId];
    const number = ++this.#asked;
    this.#changed();
    try {
      await this.#test(this.#wanted);
    } finally {
      if (number === this.#asked) {
        this.#wanted = null;
        this.#changed();
      }
    }
  }
}
