/** The lyrics strip: which voices it shows, and how far the colour has swept over a line. */
import { endBeat, endBeatOf, firstNoteBeat } from './core.ts';
import type { LyricLine, LyricsHiding, NoteTrack } from './core.ts';
import { activeLine } from './lane.ts';
import { isRightToLeft, maskedSyllables } from './words.ts';

/** A voice and the colour of who sings it; `null`: nobody on this display. */
export interface Voice<Color> { readonly track: NoteTrack; readonly color: Color | null }

/** The voices sung here, each in its first singer's colour, or all voices when nobody sings here. */
export function voicesOf<Color>(lanes: readonly { voice: number; color: Color }[], tracks: readonly NoteTrack[]): Voice<Color>[] {
  if (!lanes.length) return tracks.map(track => ({ track, color: null }));
  const first = lanes.filter((lane, i) => lanes.findIndex(l => l.voice === lane.voice) === i);
  return first.flatMap(({ voice, color }) => (tracks[voice] ? [{ track: tracks[voice], color }] : []));
}

const firstNoteAfter = (track: NoteTrack, beat: number): number => {
  const line = track.lines.find(l => endBeat(l) > beat);
  return line ? firstNoteBeat(line) : Infinity;
};

/** One voice, or both when both sing or are about to: then they share the strip. */
export function voicesAt<Voiced extends { track: NoteTrack }>(voices: readonly Voiced[], beat: number, leadInBeats: number): readonly Voiced[] {
  const [a, b] = voices;
  if (!a || !b) return voices;
  const aSings = activeLine(a.track, beat, 0, leadInBeats) !== null;
  const bSings = activeLine(b.track, beat, 0, leadInBeats) !== null;
  if (aSings && bSings) return [a, b];
  return [aSings || (!bSings && firstNoteAfter(a.track, beat) <= firstNoteAfter(b.track, beat)) ? a : b];
}

/** A line measured for the strip. Made once when the line appears. */
export interface LyricText {
  readonly line: LyricLine;
  readonly hiding: LyricsHiding;
  readonly text: string;
  /** Where each syllable ends, in pixels from where the line starts to be read. One more than syllables. */
  readonly edges: readonly number[];
  readonly rightToLeft: boolean;
  /** The line after it, '' after the last. */
  readonly next: string;
}

/** Measured with everything before it, and drawn in one piece: many scripts join their letters. */
export function measureLine(track: NoteTrack, line: LyricLine, hiding: LyricsHiding, widthOf: (text: string) => number): LyricText {
  const syllables = maskedSyllables(line, hiding);
  let text = '';
  const edges = [0, ...syllables.map(s => widthOf(text += s))];
  const next = track.lines[track.lines.indexOf(line) + 1];
  return { line, hiding, text, edges, rightToLeft: isRightToLeft(text), next: next ? maskedSyllables(next, hiding).join('') : '' };
}

/** How far the colour has come, in pixels from where the line starts to be read. */
export function sweptTo(lyric: LyricText, beat: number): number {
  const { notes } = lyric.line;
  for (let i = notes.length - 1; i >= 0; i--) {
    const note = notes[i]!;
    if (beat <= note.startBeat) continue;
    const share = Math.min(1, (beat - note.startBeat) / Math.max(1, endBeatOf(note) - note.startBeat));
    return lyric.edges[i]! + (lyric.edges[i + 1]! - lyric.edges[i]!) * share;
  }
  return 0;
}
