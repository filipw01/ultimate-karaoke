
import type { Entry, Singer, Voices } from './host.ts';
import type { Translate } from '../texts.ts';

export function parts(t: Translate, first?: string | null, second?: string | null) {
  return [first?.trim() || t('book.voice', 1), second?.trim() || t('book.voice', 2)] as const;
}

export function assignments(entry: Entry, player: (id: number) => string, t: Translate): string[] {
  const labels = parts(t, ...(entry.song.voiceNames ?? []));
  const pair = (name: string, voice?: number | null) => {
    if (!entry.song.isDuet || voice == null) return name;
    return name + ': ' + (voice === 0 || voice === 1 ? labels[voice] : labels.join(' / '));
  };
  return entry.named?.length
    ? entry.named.map(n => pair(n.who.name ?? player(n.who.voice!), n.voice))
    : entry.singers.map(s => pair(player(s.playerId), s.voice));
}


/** No choice is everyone: the first click takes one player alone, the next ones add. Choosing all is everyone again. */
export function toggled(chosen: readonly number[], active: readonly number[], id: number): number[] {
  const now = chosen.filter((other) => active.includes(other));
  const next = now.includes(id) ? now.filter((other) => other !== id) : [...now, id].sort((a, b) => a - b);
  return next.length === active.length ? [] : next;
}

/** 0 and 1 are the voices, undefined: does not sing. */
export type Voice = 0 | 1 | undefined;

export const BOTH = -1;

export function voicesOf(singers: readonly Singer[]): Voices {
  const of = (voice: number) => singers.filter((singer) => singer.voice === voice || (voice === 0 && singer.voice === BOTH)).map((singer) => singer.playerId);
  return { voice1: of(0), voice2: of(1) };
}

/** Somebody has to sing: taking the last one out changes nothing. */
export function withVoice(voices: Voices, id: number, voice: Voice): Voices {
  const without = (ids: readonly number[]) => ids.filter((other) => other !== id);
  const next = { voice1: without(voices.voice1), voice2: without(voices.voice2) };
  if (voice === 0) next.voice1.push(id);
  if (voice === 1) next.voice2.push(id);
  return next.voice1.length + next.voice2.length === 0 ? voices : next;
}

export const swapped = ({ voice1, voice2 }: Voices): Voices => ({ voice1: voice2, voice2: voice1 });

/** The place an entry lands on when it is dropped at `y`: before the first row whose middle is below. */
export function placeAt(y: number, middles: readonly number[], from: number): number {
  const before = middles.findIndex((middle) => y < middle);
  const slot = before < 0 ? middles.length : before;
  return slot > from ? slot - 1 : slot;
}
