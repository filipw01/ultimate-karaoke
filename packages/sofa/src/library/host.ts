import type { JSX } from '@solidjs/web';
import { COLUMNS, type Column } from '../settings-host.ts';

/** What guests did with a song stands beside its name: at the end of the row it would be out of sight on most screens. */
const FIRST = ['Artist', 'Plays', 'Ratings', 'Liked', 'Accuracy'] as const satisfies readonly Column[];
export const columns: readonly Field[] = ['Title', ...FIRST, ...COLUMNS.filter(c => !(FIRST as readonly Column[]).includes(c))];
export type Field = Column | 'Title';
export type RatingFilter = 'Favourites' | 'Duets' | 'Broken' | 'Blacklisted' | 'Stars1' | 'Stars2' | 'Stars3' | 'Stars4';
export interface LibraryQuery {
  search: string;
  searchIn: 'All' | 'Artist' | 'Title';
  rating?: RatingFilter | null;
  language?: string | null;
  genre?: string | null;
  /** Its first year. */
  decade?: number | null;
  tag?: string | null;
  sourceIds?: string[] | null;
  sortBy: Field;
  descending: boolean;
}
type Choice<T = string> = { value: T; count: number };
export interface FilterChoices {
  ratings: Choice<RatingFilter>[]; ratingTotal: number;
  languages: Choice[]; languageTotal: number;
  genres: Choice[]; genreTotal: number;
  decades: Choice<number>[]; decadeTotal: number;
  tags: Choice[]; tagTotal: number;
  sources: Choice[]; sourceTotal: number;
}
export interface SongSource { id: string; label: string; available: boolean; enabled: boolean; path?: string | null }
export interface SongRow {
  id: string; sourceId: string; title: string; artist: string;
  year?: number | null; language?: string | null; genre?: string | null; tags?: string | null;
  edition?: string | null; creator?: string | null; bpm: number; stars?: number | null;
  isDuet: boolean; isDraft: boolean; hasAudio: boolean; hasVideo: boolean; hasYoutube: boolean;
  chart?: string | null;
}
export interface Mark { favourite: boolean; broken: boolean; blacklisted: boolean; note: string }
export interface Rating { count: number; liked?: number | null; accuracy?: number | null }
export interface SongDetails {
  song: SongRow; voice1?: string | null; voice2?: string | null; comment?: string | null;
  usdbId?: number | null; usdbViews?: number | null; youtubeId?: string | null;
  hasPicture: boolean; chorusSec?: number | null; text?: string | null; textError?: string | null;
  gapMs: number; videoGapSec?: number | null; startSec?: number | null; endMs?: number | null;
  notes?: { singingEndsSec: number; phrases: number; notes: number; goldenShare: number; rapNotes: number;
    freestyleNotes: number; lowest?: string | null; highest?: string | null } | null;
  files: { kind: 'Chart'|'Audio'|'Vocals'|'Instrumental'|'Video'|'Cover'|'Background'; name: string; exists: boolean }[];
  problems: string[];
}
export interface Singer { playerId: number; voice: number }
export interface Voices { voice1: number[]; voice2: number[] }
interface PartyRow {
  song: Pick<SongRow, 'id'|'title'|'artist'|'isDuet'> & { unavailable?: string | null; voiceNames?: readonly [string | null, string | null] };
  guest?: { name: string; fromBefore: boolean } | null;
}
export interface RequestRow extends PartyRow { id: string }
export interface Entry extends PartyRow {
  id: number;
  singers: Singer[];
  named?: { who: { name?: string; voice?: number }; voice?: number | null }[];
}
type Action<A extends unknown[] = []> = (...args: A) => unknown;
export interface SongsHost {
  columns(): readonly Field[];
  query(): LibraryQuery;
  changeQuery(change: Partial<LibraryQuery>): Promise<void>;
  sources(): readonly SongSource[];
  result(): { filters: FilterChoices; total: number } | undefined;
  scanning(): { songs: number; files: number } | undefined;
  rowCount(): number;
  songAt(row: number): SongRow | undefined;
  selectedRow(): number;
  select(id: string | undefined): void;
  markOf(id: string): Mark;
  changeMark: Action<[string, Partial<Mark>]>;
  numbers(): { plays: Record<string, number>; ratings: Record<string, Rating> };
  failures(): ReadonlyMap<string, { atMs: number; reason: string }>;
  songDetails(id: string): Promise<SongDetails | null>;
  pictureOf(id: string): string;
  showSongInFolder: Action<[string]>;
  openSongOnUsdb: Action<[string]>;
  openSongOnYoutube: Action<[string]>;
  edit: Action<[SongRow]>;
  addFolder: Action;
  party(): { queue: readonly Entry[]; requests: readonly RequestRow[]; newSongsFor: number[] };
  activePlayers(): number[];
  playerName(id: number): string;
  setNewSongsFor: Action<[number[]]>;
  enqueue: Action<[string, number[]]>;
  setWhoSings: Action<[number, { players: number[]; voices?: Voices }]>;
  moveInQueue: Action<[number, number]>;
  removeFromQueue: Action<[number]>;
  clearQueue: Action;
  acceptRequest: Action<[string]>;
  dismissRequest: Action<[string]>;
  shortcuts?: Action;
  session?: { label: string; open: Action };
  /** The music between songs: its switch, title and another one. */
  music?: () => JSX.Element;
}

/** What was sung or liked most is looked for first; a second click turns it round. */
const BEST_FIRST: readonly Field[] = ['Plays', 'Ratings', 'Liked', 'Accuracy'];
export const sortedBy = (now: LibraryQuery, sortBy: Field) => ({
  sortBy, descending: now.sortBy === sortBy ? !now.descending : BEST_FIRST.includes(sortBy),
});
export const sourceOf = (host: Pick<SongsHost, 'sources'>, song: SongRow) => host.sources().find(s => s.id === song.sourceId);
export function cell(host: SongsHost, song: SongRow, field: Field) {
  switch (field) {
    case 'Title': return song.title;
    case 'Artist': return song.artist;
    case 'Year': return song.year;
    case 'Language': return song.language;
    case 'Genre': return song.genre;
    case 'Tags': return song.tags;
    case 'Edition': return song.edition;
    case 'Creator': return song.creator;
    case 'Bpm': return song.bpm ? Math.round(song.bpm) : '';
    case 'Rating': return '★'.repeat(song.stars ?? 0);
    case 'Source': return sourceOf(host, song)?.label ?? song.sourceId;
    case 'Media': return [song.hasAudio && '♫', song.hasVideo && '▣', song.hasYoutube && '▶'].filter(Boolean).join(' ');
    case 'Plays': return host.numbers().plays[song.id];
    case 'Ratings': return host.numbers().ratings[song.id]?.count;
    case 'Liked': return host.numbers().ratings[song.id]?.liked?.toFixed(1);
    case 'Accuracy': return host.numbers().ratings[song.id]?.accuracy?.toFixed(1);
  }
}
