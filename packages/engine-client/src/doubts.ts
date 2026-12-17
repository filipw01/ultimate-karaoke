/** What in a new draft is worth a look: one rule for the editor's ⚠ and for the library's "needs a look". */
import type { LyricsMatch, Quality, QueueItem } from './types.ts';

export type Doubt =
  /** The aligner was unsure about this line. */
  | { readonly kind: 'unsure'; readonly line: number; readonly startMs: number }
  /** Nobody sings so long a line: line breaks are missing. */
  | { readonly kind: 'long'; readonly line: number; readonly startMs: number; readonly syllables: number }
  /** Singing without notes: words are missing, or it is a backing voice. */
  | { readonly kind: 'unsung'; readonly startMs: number; readonly endMs: number }
  /** The song may be twice or half as fast as the draft says. `bpm`: the chart's. */
  | { readonly kind: 'tempo'; readonly bpm: number }
  /** LRCLIB had these lyrics under another name. */
  | { readonly kind: 'lyrics'; readonly artist: string; readonly title: string };

export type DoubtKind = Doubt['kind'];

/** From this share of unsure syllables on, two of three such lines move when the song is made again; with any unsure syllable only one of four. */
const UNSURE_SHARE = 0.4;
/** Shorter ones are mostly backing voices and shouts. */
const UNSUNG_MS = 5000;
/** Of the beat trackers. */
const OTHER_TEMPO_SHARE = 0.5;

/** Those of the song first, then in song order. Nothing for a chart without `quality`. */
export function doubtsOf(quality: Quality | null | undefined, match?: LyricsMatch | null): Doubt[] {
  const song: Doubt[] = match && !(match.same_artist && match.same_title) ? [{ kind: 'lyrics', artist: match.found.artist, title: match.found.title }] : [];
  if (!quality) return song;
  const { tempo, voice: { longest_gap: gap } } = quality;
  if (tempo.heard?.length && (tempo.halved ?? 0) + (tempo.doubled ?? 0) >= OTHER_TEMPO_SHARE * tempo.heard.length) {
    song.push({ kind: 'tempo', bpm: tempo.chart_bpm });
  }
  const long = new Set(quality.lines.long.map(({ line }) => line));
  const places: (Doubt & { readonly startMs: number })[] = [
    ...quality.lines.long.map(({ line, start_ms, syllables }) => ({ kind: 'long', line, startMs: start_ms, syllables }) as const),
    ...quality.low_confidence.lines.filter(({ line, low, syllables }) => low >= UNSURE_SHARE * syllables && !long.has(line))
      .map(({ line, start_ms }) => ({ kind: 'unsure', line, startMs: start_ms }) as const),
    ...(gap && gap.end_ms - gap.start_ms >= UNSUNG_MS ? [{ kind: 'unsung', startMs: gap.start_ms, endMs: gap.end_ms } as const] : []),
  ];
  return [...song, ...places.sort((a, b) => a.startMs - b.startMs)];
}

/** Of a song in the queue's list. */
export const doubtsOfSong = ({ steps, lyrics_match }: Pick<QueueItem, 'steps' | 'lyrics_match'>): Doubt[] =>
  doubtsOf(steps.find(({ step }) => step === 'write')?.quality, lyrics_match);
