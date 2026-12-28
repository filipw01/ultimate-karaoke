/**
 * Who stands where, worked out once when the song begins: the TV's song, its result and the plan between songs, and by the
 * same table of cases (`test/rows-cases.json`) the phone's page.
 *
 * One voice sung: one to four singers have a row each. From five on they stand in pairs, in the order of their
 * microphones, and the last of an odd number has a full row.
 *
 * Both voices of a duet sung: the first voice's rows are above, under its words at the top; the second's below, over its
 * words at the bottom. Nobody stands on the other voice's side. Up to four singers, each of them has a row: lanes stand
 * side by side only from five on, and then each voice's rows are as `APART` says.
 */

/** 0 or 1 for a part of a duet; anything else is a song with one voice. */
export type Voice = number | null | undefined;

export interface Place {
  /** From the top, 0 first. */
  readonly row: number;
  /** From the left, 0 first, and how many stand in the row. */
  readonly column: number;
  readonly of: number;
}

export interface RowPlan {
  /** One for each singer, in their order. */
  readonly places: readonly Place[];
  readonly rows: number;
  /** So many of the rows are the upper ones: above the words, or the first voice's. */
  readonly above: number;
  /** Both voices are sung: their words are apart, at the top and at the bottom. */
  readonly apart: boolean;
}

/** From so many singers on they stand side by side: with one voice in pairs. */
export const PAIRS_FROM = 5;
/**
 * Of five singers and more, so many of a voice: so many in each row, counted from that voice's words. With these no screen
 * has more than four rows.
 */
const APART: readonly (readonly number[])[] = [[], [1], [1, 1], [2, 1], [2, 2], [3, 2], [3, 3], [3, 2, 2]];

/** `voices`: what each one sings, in the order of the microphones. */
export function rowPlan(voices: readonly Voice[]): RowPlan {
  const all = voices.map((_, i) => i);
  const [first, second] = [0, 1].map(voice => all.filter(i => voices[i] === voice)) as [number[], number[]];
  if (first.length && second.length) {
    // The second voice's words are below: its first row is the lowest one. Read from the top left, the order stays.
    const sizes = (count: number): readonly number[] => (voices.length < PAIRS_FROM ? Array<number>(count).fill(1) : APART[count]!);
    const above = cut(first, sizes(first.length));
    return planOf([...above, ...cut(second, sizes(second.length).toReversed())], above.length, true);
  }
  // One voice only, also when nobody sings a duet's other one.
  if (voices.length < PAIRS_FROM) return planOf(all.map(i => [i]), Math.ceil(voices.length / 2), false);
  const rows = cut(all, Array.from({ length: Math.ceil(all.length / 2) }, () => 2));
  return planOf(rows, Math.ceil(rows.length / 2), false);
}

/** The singers in rows of these sizes; the last may have fewer. */
function cut(singers: readonly number[], sizes: readonly number[]): number[][] {
  let at = 0;
  return sizes.map(size => singers.slice(at, (at += size)));
}

function planOf(rows: readonly (readonly number[])[], above: number, apart: boolean): RowPlan {
  const places: Place[] = [];
  rows.forEach((singers, row) => singers.forEach((singer, column) => {
    places[singer] = { row, column, of: singers.length };
  }));
  return { places, rows: rows.length, above, apart };
}
