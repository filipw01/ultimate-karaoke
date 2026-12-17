import { FakeAudio, FakeEngine, memorySettings, songOf } from '../demo/fakes.ts';
import { keyName } from '@uk/editor-model';
import type { FakeAudioOptions } from '../demo/fakes.ts';
import { beatToX, pitchToY } from '@uk/editor-view';
import type { Press } from '@uk/editor-view';
import en from '../languages/en.json' with { type: 'json' };
import { openSession } from '../src/session.ts';
import type { Focus, KeyDown, Session } from '../src/session.ts';
import { say } from '../src/texts.ts';
export { say };
import type { Translate } from '../src/texts.ts';

export const t: Translate = (key, ...args) => en[key].replace(/\{(\d)\}/g, (_, i) => String(args[i]));

/** A song with one beat every 50 ms and beat 0 at 1000 ms, as in the tests of packages/editor-model. `_` is a space. */
export const chart = (...lines: string[]): string =>
  ['#TITLE:Song', '#ARTIST:Band', '#BPM:300', '#GAP:1000', ...lines.map(line => line.replaceAll('_', ' ')), 'E'].join('\n');

export const LINES = [': 0 4 60 Hel', ': 4 4 62 lo_', '- 9', '* 12 4 64 world_', ': 20 4 65 a', ': 24 4 67 gain_'];

export interface Opened {
  session: Session;
  engine: FakeEngine;
  audio: FakeAudio;
  settings: ReturnType<typeof memorySettings>;
  /** The clock goes on, the sound tells about it, the page draws. */
  pass: (ms: number) => Promise<void>;
  /** Only the clock goes on. */
  wait: (ms: number) => void;
  key: (keys: string, focus?: Focus, more?: Partial<KeyDown>) => boolean;
  /** As `: 0 4 60 Hel_`. */
  notes: () => string[];
  toast: () => string | null;
}

/** Promises that are ready run. */
export const settle = () => new Promise<void>(done => setImmediate(done));

export async function open(
  text = chart(...LINES), prepare: (o: Pick<Opened, 'engine' | 'audio' | 'settings'>) => void = () => {},
  sound: Partial<FakeAudioOptions> = {},
): Promise<Opened> {
  let now = 1000;
  const engine = new FakeEngine({ song: songOf(text, 60) });
  const audio = new FakeAudio({ now: () => now, durationMs: 60_000, ...sound });
  const settings = memorySettings();
  prepare({ engine, audio, settings });
  const session = await openSession({ id: 'song', engine, audio, host: { settings }, now: () => now });
  session.resize(1000, 600);
  await settle();
  const pass = async (ms: number): Promise<void> => {
    for (let left = ms; left > 0; left -= 20) {
      now += Math.min(20, left);
      audio.tick();
      session.frame();
      await settle();
    }
  };
  await pass(100);
  return {
    session, engine, audio, settings, pass,
    wait: ms => (now += ms),
    key: (keys, focus = 'page', more = {}) => {
      now += 200;
      return session.keyDown({ ...pressed(keys), timeStamp: now, ...more }, focus);
    },
    notes: () => session.state.editor.chart.notes.map(n => ('pitch' in n
      ? `${n.isGolden ? '*' : ':'} ${n.startBeat} ${n.duration} ${n.pitch} ${n.syllable.replaceAll(' ', '_')}` : `- ${n.startBeat}`)),
    toast: () => session.state.toast && say(t, session.state.toast.message),
  };
}

const SIGNS: Record<string, string> = { Comma: ',', Period: '.', Space: ' ' };

/** The event of a key named as in the key map. */
export function pressed(keys: string): KeyDown {
  const parts = keys.split('+');
  const name = parts.at(-1)!;
  const has = (modifier: string) => parts.slice(0, -1).includes(modifier);
  const letter = /^[A-Z]$/.test(name);
  const event: KeyDown = {
    key: SIGNS[name] ?? (letter && !has('Shift') ? name.toLowerCase() : name), code: letter ? `Key${name}` : /^\d$/.test(name) ? `Digit${name}` : name,
    ctrlKey: has('Mod'), metaKey: false, altKey: has('Alt'), shiftKey: has('Shift'), repeat: false, isComposing: false, keyCode: 0, timeStamp: 0,
  };
  if (keyName(event) !== keys) throw new Error(`${keys} became ${keyName(event)}`);
  return event;
}

export const pointAt = ({ stage }: Session, beat: number, pitch: number): Press =>
  ({ x: beatToX(stage.view, beat), y: pitchToY(stage.view, pitch), button: 0, shift: false, mod: false, alt: false });
