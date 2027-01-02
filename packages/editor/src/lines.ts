/** The song's lines as text, for the list under the preview: whose they are, when they are sung, and how far the singing has come. */
import { BOTH, isDuetChart, isNote, sungBy } from '@uk/chart';
import type { ChartElement, ChartNote, Singer, SungBy } from '@uk/chart';
import { msAt } from '@uk/editor-model';
import type { EditorState } from '@uk/editor-model';

export interface SongLine {
  /** null: the song has one singer. */
  readonly singer: SungBy | null;
  /** From its first note to the end of its last. */
  readonly startMs: number;
  readonly endMs: number;
  readonly text: string;
  /** When each syllable begins, and how much of `text` is sung from then on. */
  readonly syllables: readonly { readonly startMs: number; readonly sung: number }[];
}

/** A place that was asked for comes back from the sound rounded to a sample, and may be just before the note. */
const NEAR_MS = 5;

/** In the order they are sung. What both singers sing alike is one line. */
export function songLines(editor: EditorState): SongLine[] {
  const { notes } = editor.chart;
  if (!isDuetChart(notes)) return linesOf(notes).map(line => lineOf(editor, line, null));
  const [first, second] = ([1, 2] as const).map(singer => linesOf(notes.filter(one => one.singer == null || sungBy(one, singer))));
  const key = (line: readonly ChartNote[]) => line.map(note => note.id).join();
  const ofSecond = new Set(second!.map(key));
  const ofFirst = new Set(first!.map(key));
  const of = (line: readonly ChartNote[], singer: Singer) => lineOf(editor, line, ofFirst.has(key(line)) && ofSecond.has(key(line)) ? BOTH : singer);
  return [...first!.map(line => of(line, 1)), ...second!.filter(line => !ofFirst.has(key(line))).map(line => of(line, 2))]
    .sort((a, b) => a.startMs - b.startMs);
}

/** Which lines are sung now: in a duet there can be two. Between two lines it is the one before; none before the first. */
export function linesAt(lines: readonly SongLine[], ms: number): number[] {
  const begun = lines.flatMap(({ startMs }, i) => (startMs <= ms + NEAR_MS ? [i] : []));
  const sung = begun.filter(i => ms < lines[i]!.endMs);
  return sung.length ? sung : begun.slice(-1);
}

/** How many letters of the line have been sung, or are being sung. */
export const sungOf = ({ syllables }: SongLine, ms: number): number => syllables.findLast(({ startMs }) => startMs <= ms + NEAR_MS)?.sung ?? 0;

function linesOf(elements: readonly ChartElement[]): ChartNote[][] {
  const lines: ChartNote[][] = [[]];
  for (const element of elements) {
    if (isNote(element)) lines.at(-1)!.push(element);
    else lines.push([]);
  }
  return lines.filter(line => line.length);
}

function lineOf(editor: EditorState, notes: readonly ChartNote[], singer: SungBy | null): SongLine {
  let text = '';
  const syllables = notes.map(({ startBeat, syllable }) => {
    text += text ? syllable : syllable.trimStart();
    return { startMs: msAt(editor, startBeat), sung: text.length };
  });
  const ends = notes.map(({ startBeat, duration }) => startBeat + duration);
  return { singer, startMs: syllables[0]!.startMs, endMs: msAt(editor, Math.max(...ends)), text: text.trimEnd(), syllables };
}
