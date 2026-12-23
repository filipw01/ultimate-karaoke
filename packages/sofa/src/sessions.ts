import type { PersonLine, SessionView, SungSong } from './sessions-host.ts';
import type { Translate } from './texts.ts';

const speedText = (speed: number): string => `${Number(speed.toFixed(2))}×`;

/** Of a session and of a singer: `SingingSession::MAX_NAME_LENGTH`, `PlayerConfig::MAX_NAME_LENGTH`. */
export const MAX_SESSION_NAME = 40;
export const MAX_SINGER_NAME = 24;

export const sessionName = (t: Translate, session: SessionView): string => session.name ?? t('session.date_name', Date.parse(session.startedAtUtc));

/** "Saturday, 19 December", with the year where it is another one. */
export function eveningName(t: Translate, { name, startedAtUtc }: SessionView, now = Date.now()): string {
  if (name) return name;
  const started = Date.parse(startedAtUtc);
  return t(new Date(started).getFullYear() === new Date(now).getFullYear() ? 'session.evening_name' : 'session.evening_name_year', started);
}

export const songsText = (t: Translate, songs: number): string => (songs === 1 ? t('session.one_song') : t('session.songs', songs));

/** A name as the core keeps it (`clean_name`): trimmed, the spaces in it single, cut. null: blank. */
export function cleanName(typed: string, longest: number): string | null {
  return [...typed.trim().replace(/\s+/g, ' ')].slice(0, longest).join('').trimEnd() || null;
}

/**
 * What the field shows when the core has another name, for example from a phone. Not while that is what the field already says: "Anna "
 * is kept as "Anna", and writing that back would swallow the space just typed.
 */
export const adopted = (typed: string, kept: string | null): string => (cleanName(typed, MAX_SINGER_NAME) === kept ? typed : kept ?? '');

/** As on the score screen. */
export const percent = (share: number | null): string => (share === null ? '—' : `${Math.round(share * 100)} %`);

export const whenText = (t: Translate, { startedAtUtc, endedAtUtc }: SessionView, songs: number): string => (endedAtUtc === null
  ? t('session.summary_running', Date.parse(startedAtUtc), songs)
  : t('session.summary_when', Date.parse(startedAtUtc), Date.parse(endedAtUtc), songs));

/** "stopped at 1:20  ·  Sung at 0.8×" */
export const noteOf = (t: Translate, song: SungSong): string => [
  song.finished ? '' : t('session.summary_stopped', song.sungSec),
  Math.abs(song.speed - 1) > 0.001 ? t('display.sung_at_speed', speedText(song.speed)) : '',
].filter(Boolean).join('  ·  ');

// ──── Who has which colour ────

/** The chart has eight colours; a ninth could not be told from one of them. */
export const MAX_LINES = 8;

/** Person → colour 1 to 8, while they are shown. */
export type Slots = ReadonlyMap<string, number>;

const freeSlot = (slots: Slots): number | undefined => {
  const taken = new Set(slots.values());
  return Array.from({ length: MAX_LINES }, (_, i) => i + 1).find(slot => !taken.has(slot));
};

/** Another choice of songs: who was shown and is in it keeps their colour, the free ones go to the people with the most songs. */
export function slotsFor(people: readonly PersonLine[], before: Slots = new Map()): Slots {
  const present = new Set(people.map(person => person.personKey));
  const slots = new Map([...before].filter(([key]) => present.has(key)));
  for (const { personKey } of people) {
    const free = freeSlot(slots);
    if (free === undefined) break;
    if (!slots.has(personKey)) slots.set(personKey, free);
  }
  return slots;
}

/** Somebody is switched on (no colour left: they stay off) or off. Nobody else's colour changes. */
export function withPerson(slots: Slots, personKey: string, on: boolean): Slots {
  const next = new Map(slots);
  const free = freeSlot(slots);
  if (!on) next.delete(personKey);
  else if (!next.has(personKey) && free !== undefined) next.set(personKey, free);
  return next;
}
