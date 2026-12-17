/** One thing in a new draft that is worth a look. By itself, so that who only needs the type isn't given the browser's. */
export type Doubt =
  /** The aligner was unsure about this line. */
  | { readonly kind: 'unsure'; readonly line: number; readonly startMs: number }
  /** Nobody sings so long a line: line breaks are missing. */
  | { readonly kind: 'long'; readonly line: number; readonly startMs: number; readonly syllables: number }
  /** Singing without notes: words are missing, or it is one without words. */
  | { readonly kind: 'unsung'; readonly startMs: number; readonly endMs: number }
  /** Not reported any more; goes when the app no longer names it. */
  | { readonly kind: 'tempo'; readonly bpm: number }
  /** LRCLIB had these lyrics under another name. */
  | { readonly kind: 'lyrics'; readonly artist: string; readonly title: string };
