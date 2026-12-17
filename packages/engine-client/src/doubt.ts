/** One thing in a new draft that is worth a look. By itself, so that who only needs the type isn't given the browser's. */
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
