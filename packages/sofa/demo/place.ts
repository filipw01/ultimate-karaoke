/** The place "Songs" with made songs: tonight's names, listening and choosing names on top of what the table's host does. */
import { createSignal } from 'solid-js';
import type { Entry, SongDetails, SongRow } from '../src/library/host.ts';
import type { Listening, Named, PlaceHost } from '../src/library/place-host.ts';
import { fakeSongs } from './songs.ts';

const WORDS = ['The street is wet, the lamps are low', 'I count the steps from door to door', 'And every window that I know', 'Is not a window any more'];
const chart = (isDuet: boolean) => {
  const voice = WORDS.concat(WORDS, WORDS, WORDS).map((line, i) => `${line.split(' ').map((word, n) => `: ${i * 40 + n * 4} 3 5 ${n ? ' ' : ''}${word}`).join('\n')}\n- ${i * 40 + 38}`).join('\n');
  return `#TITLE:Made\n#BPM:240\n${isDuet ? `P1\n${voice}\nP2\n${voice}` : voice}\nE\n`;
};
export const LONG = { title: 'Zanim zgaśnie ostatnia lampa na Piotrkowskiej (wersja z chórem i orkiestrą)', artist: 'Halina Wrona i Nocna Zmiana z Zespołem Pieśni i Tańca' };

export function fakePlace(calls: string[], lang = 'en') {
  const songs = fakeSongs(calls, lang);
  const [people, setPeople] = createSignal<readonly string[]>(['Ania', 'Tomek', 'Babcia Zosia', 'Kuba', 'Ola']);
  const [named, setNamed] = createSignal<Record<number, readonly Named[]>>({});
  /** As many as there are microphones. */
  const [most, setMost] = createSignal(4);
  const [listening, hear] = createSignal<Listening | undefined>(undefined);
  const rows = new Map<string, SongRow>();
  /** The first song of the list has the longest names. */
  const real = (song: SongRow | undefined) => {
    if (!song) return undefined;
    const row = song.id === '4' ? { ...song, ...LONG } : song;
    rows.set(row.id, row);
    return row;
  };
  const all = () => Array.from({ length: songs.rowCount() }, (_, i) => songs.songAt(i)!);
  const find = (id: string) => rows.get(id) ?? real(all().find(song => song.id === id));
  void songs.changeQuery({ sortBy: 'Title', descending: false });
  const COLORS = ['#4da3ff', '#ff4d5e'];
  const singersOf = (entry: Entry) => named()[entry.id] ?? [];
  const host: PlaceHost = {
    ...songs,
    songAt: row => real(songs.songAt(row)),
    songById: find,
    async songDetails(id) {
      const details = (await songs.songDetails(id))!;
      return { ...details, song: find(id)!, text: chart(details.song.isDuet), chorusSec: 62, comment: 'Made for the tests', usdbId: 12345, usdbViews: 3210 } satisfies SongDetails;
    },
    anySong: not => all().find(song => song.id !== not && !songs.markOf(song.id).broken)?.id,
    make: search => calls.push(`make ${search}`),
    people: () => people().map((name, i) => ({ who: { name }, name, color: COLORS[i], mark: i ? 'striped' as const : 'plain' as const })),
    mostSingers: most,
    async addPerson(name) {
      if (name === 'Red') throw new Error('This is the name of a microphone.');
      setPeople(now => (now.includes(name) ? now : [...now, name]));
      return name;
    },
    singersOf,
    async setSingers(entry, singers) {
      setNamed(now => ({ ...now, [entry.id]: singers }));
    },
    async addSong(id, singers) {
      calls.push(`add ${id} ${singers.map(one => ('name' in one.who ? one.who.name : one.who.voice)).join('+')}`);
      await songs.enqueue(id, []);
      setNamed(now => ({ ...now, [songs.party().queue.at(-1)!.id]: singers }));
    },
    async singNow(id, singers) {
      calls.push(`sing ${id} ${singers.length}`);
    },
    listening,
    async listen(id, fromSec) {
      calls.push(`listen ${id} ${fromSec}`);
      hear({ id, isLoading: false, isPlaying: true, lengthSec: 214, positionSec: () => fromSec });
    },
    pauseOrPlay: () => hear(now => now && { ...now, isPlaying: !now.isPlaying }),
    seek: sec => {
      calls.push(`seek ${Math.round(sec)}`);
      hear(now => now && { ...now, positionSec: () => sec });
    },
    stopListening: () => void hear(undefined),
  };
  return { host, setMost, setNamed, setPeople };
}
