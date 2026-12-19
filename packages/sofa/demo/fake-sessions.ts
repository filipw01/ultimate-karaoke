/** A history that only pretends: three evenings, and a party that runs. The sums are the core's (crates/uk-core/src/history), only shorter. */
import type { PersonLine, ScoreLines, SessionSummaryView, SessionView, SessionsHost, SessionsView, SingerSlot, SingerStats } from '../src/sessions-host.ts';
import { MAX_SINGER_NAME, cleanName } from '../src/sessions.ts';

/** `SingingSession::EVENING_IDLE`. */
const EVENING_IDLE_MS = 6 * 3600 * 1000;

export interface Sung {
  readonly artist: string;
  readonly title: string;
  readonly startedAtUtc: string;
  readonly sungSec: number;
  readonly lengthSec: number;
  readonly speed: number;
  readonly sessionId: number | null;
  /** Name and share. */
  readonly singers: readonly (readonly [string, number])[];
}

const SONGS = [
  ['ABBA', 'Dancing Queen'], ['Queen', 'Bohemian Rhapsody'], ['Queen & David Bowie', 'Under Pressure'], ['a-ha', 'Take On Me'], ['Perfect', 'Autobiografia'],
  ['Journey', 'Don\'t Stop Believin\''], ['Meat Loaf', 'I\'d Do Anything for Love (But I Won\'t Do That)'], ['宇多田ヒカル', 'First Love'], ['Adele', 'Rolling in the Deep'],
] as const;
const HOUR = 3_600_000;

/** `names[k]` sings every (k + 1)th song, better and better. */
export function evening(start: string, count: number, names: readonly string[], sessionId: number | null): Sung[] {
  return Array.from({ length: count }, (_, i) => {
    const [artist, title] = SONGS[(i * 2 + names.length) % SONGS.length]!;
    const singers = names.flatMap((name, k) => (i % (k + 1) ? [] : [[name, Math.min(1, 0.45 + 0.08 * k + 0.3 * (i / count) + 0.12 * Math.sin(i * 2.1 + k * 1.7))] as const]));
    const lengthSec = 215 + i * 4;
    return { artist, title, startedAtUtc: new Date(Date.parse(start) + i * HOUR / 10).toISOString(), sungSec: i === 3 ? 80 : lengthSec, lengthSec, speed: i === 5 ? 0.8 : 1, sessionId, singers };
  });
}

const isPlay = (song: Sung) => song.sungSec * 2 >= song.lengthSec;
const average = (shares: readonly number[]) => shares.reduce((sum, share) => sum + share, 0) / shares.length;

export function linesOf(history: readonly Sung[]): ScoreLines {
  const songs = history.filter(song => isPlay(song) && song.singers.length);
  const points = new Map<string, { songIndex: number; share: number }[]>();
  songs.forEach((song, songIndex) => song.singers.forEach(([name, share]) => points.set(name, [...points.get(name) ?? [], { songIndex, share }])));
  const people = [...points].map(([displayName, all]): PersonLine => {
    const shares = all.map(point => point.share);
    return { personKey: displayName.toLowerCase(), displayName, points: all, average: average(shares), best: Math.max(...shares), latest: shares.at(-1)! };
  });
  const at = (i: number) => Date.parse(songs[i]!.startedAtUtc);
  return {
    songs: songs.map(({ artist, title, startedAtUtc }) => ({ artist, title, startedAtUtc })),
    people: people.sort((a, b) => b.points.length - a.points.length || a.displayName.localeCompare(b.displayName)),
    evenings: songs.map((_, i) => i).filter(i => i === 0 || at(i) - at(i - 1) >= 6 * HOUR),
  };
}

export function summaryOf(songs: readonly Sung[]): SessionSummaryView {
  const results = songs.flatMap((song, songIndex) => song.singers.map(([name, share]) => ({ song, songIndex, name, share })));
  const best = results.filter(({ song }) => isPlay(song)).reduce<(typeof results)[number] | null>((top, one) => (top && top.share >= one.share ? top : one), null);
  const singers = [...new Set(results.map(({ name }) => name))].map((displayName): SingerStats => {
    const own = results.filter(({ name }) => name === displayName);
    const shares = own.filter(({ song }) => isPlay(song)).map(({ share }) => share);
    return { personKey: displayName.toLowerCase(), displayName, songs: own.length, average: shares.length ? average(shares) : null, best: shares.length ? Math.max(...shares) : null };
  });
  return {
    songs: songs.map(song => ({
      artist: song.artist, title: song.title, startedAtUtc: song.startedAtUtc, sungSec: song.sungSec, finished: song.sungSec >= song.lengthSec, speed: song.speed,
      countsAsPlay: isPlay(song),
      singers: song.singers.map(([displayName, share]) => ({ displayName, share, isBest: best?.song === song && best.name === displayName })),
    })),
    best: best && { displayName: best.name, share: best.share, score: Math.round(best.share * 10000), artist: best.song.artist, title: best.song.title },
    singers: singers.sort((a, b) => (b.average ?? -1) - (a.average ?? -1)),
    scores: linesOf(songs),
  };
}

export class FakeSessions implements SessionsHost {
  readonly calls: string[] = [];
  /** The next command is refused with this. */
  refuses: string | null = null;
  history: readonly Sung[];
  #sessions: readonly Omit<SessionView, 'songs'>[];
  #singers: readonly SingerSlot[] = [
    { playerId: 1, color: 'blue', name: 'Anna' }, { playerId: 2, color: 'red', name: null }, { playerId: 3, color: 'green', name: null },
  ];
  readonly #listeners = new Set<(view: SessionsView) => void>();
  readonly #now: () => Date;

  constructor(now = () => new Date()) {
    this.#now = now;
    const guests = ['Anna', 'Bartek', 'Player 3', 'Kasia', 'Tom', 'Zoë', 'Minh', 'Ola', 'Maximiliane-Charlotte', 'Jo'];
    this.#sessions = [
      { id: 1, name: 'New Year\'s Eve', startedAtUtc: '2025-12-31T19:02:00Z', endedAtUtc: '2026-01-01T00:40:00Z' },
      { id: 2, name: null, startedAtUtc: '2026-11-21T18:30:00Z', endedAtUtc: '2026-11-21T21:05:00Z' },
      { id: 3, name: 'Anna\'s birthday', startedAtUtc: '2026-12-12T18:45:00Z', endedAtUtc: '2026-12-12T22:10:00Z' },
    ];
    this.history = [
      ...evening('2025-12-31T19:10:00Z', 14, guests, 1), ...evening('2026-11-21T18:35:00Z', 1, guests.slice(0, 2), 2), ...evening('2026-12-12T18:50:00Z', 9, guests.slice(0, 3), 3),
    ];
  }

  get view(): SessionsView {
    const all = this.#sessions.map(session => ({ ...session, songs: this.#of(session.id).length }));
    return {
      open: all.find(session => session.endedAtUtc === null) ?? null, past: all.filter(session => session.endedAtUtc !== null).reverse(),
      hasScores: this.history.length > 0, singers: this.#singers,
    };
  }

  #of(sessionId: number): readonly Sung[] {
    return this.history.filter(song => song.sessionId === sessionId);
  }

  onView(listener: (view: SessionsView) => void): () => void {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  }

  #tell(call?: string): void {
    if (call) this.calls.push(call);
    for (const listener of this.#listeners) listener(this.view);
  }

  #refuse(): void {
    const { refuses } = this;
    this.refuses = null;
    if (refuses) throw new Error(refuses);
  }

  /** Songs ended, as the core takes them: an evening nobody sang in for six hours ends at its last song, and the
   * first song opens the next. */
  sing(count = 1): void {
    const now = this.#now();
    const open = this.view.open;
    const ends = (song: Sung) => Date.parse(song.startedAtUtc) + song.sungSec * 1000;
    const last = open && Math.max(Date.parse(open.startedAtUtc), ...this.#of(open.id).map(ends));
    if (open && now.getTime() - last! >= EVENING_IDLE_MS) {
      const endedAtUtc = new Date(last!).toISOString();
      this.#sessions = this.#sessions.map(session => (session.id === open.id ? { ...session, endedAtUtc } : session));
    }
    if (!this.view.open) {
      const id = Math.max(0, ...this.#sessions.map(session => session.id)) + 1;
      this.#sessions = [...this.#sessions, { id, name: null, startedAtUtc: now.toISOString(), endedAtUtc: null }];
    }
    const names = this.#singers.map(singer => singer.name ?? `Player ${singer.playerId}`);
    this.history = [...this.history, ...evening(now.toISOString(), count, names, this.view.open!.id)];
    this.#tell();
  }

  /** Nothing was ever sung. */
  forget(): void {
    this.history = [];
    this.#sessions = [];
    this.#tell();
  }

  /** Microphones came or went, or a phone named somebody. */
  setSingers(singers: readonly SingerSlot[]): void {
    this.#singers = singers;
    this.#tell();
  }

  setSingerName = async (playerId: number, name: string) => {
    this.#refuse();
    this.#singers = this.#singers.map(singer => (singer.playerId === playerId ? { ...singer, name: cleanName(name, MAX_SINGER_NAME) } : singer));
    this.#tell(`setSingerName ${playerId} "${name}"`);
  };

  summaryOf = async (sessionId: number) => {
    this.#refuse();
    return summaryOf(this.#of(sessionId));
  };

  scoreLines = async (sessionId: number | null) => {
    this.#refuse();
    return linesOf(sessionId === null ? this.history : this.#of(sessionId));
  };
}
