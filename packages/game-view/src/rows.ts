/**
 * Who stands where, worked out once when the song begins: the TV's song, its result and the plan between songs, and by the
 * same table of cases (`test/rows-cases.json`) the phone's page. One to four singers have a row each. From five on they
 * stand in pairs, in the order of their microphones, and the last of an odd number has a full row.
 */

/** 0 or 1 for a part of a duet; anything else is a song with one voice. */
export type Voice = number | null | undefined;

export interface Place {
  /** From the top, 0 first. */
  readonly row: number;
  readonly side: 'full' | 'left' | 'right';
  /** In a duet: on the other side of the words than the own voice's. */
  readonly away: boolean;
}

export interface RowPlan {
  /** One for each singer, in their order. */
  readonly places: readonly Place[];
  readonly rows: number;
  /** So many of the rows are above the words. */
  readonly above: number;
}

/** From so many singers on they stand in pairs. */
export const PAIRS_FROM = 5;
/** The notes would be too low in more. */
const MOST_ROWS = 4;

/** `voices`: what each one sings, in the order of the microphones. */
export function rowPlan(voices: readonly Voice[]): RowPlan {
  const all = voices.map((_, i) => i);
  if (voices.length < PAIRS_FROM) return planOf(all.map(i => [i]), Math.ceil(voices.length / 2), voices);

  const [first, second] = [0, 1].map(voice => all.filter(i => voices[i] === voice)) as [number[], number[]];
  // One voice only, also when nobody sings a duet's other one.
  if (!first.length || !second.length) {
    const rows = pairs(all);
    return planOf(rows, Math.ceil(rows.length / 2), voices);
  }
  // Two odd groups of eight: the last of the larger one goes to the smaller one's free half.
  if (Math.ceil(first.length / 2) + Math.ceil(second.length / 2) > MOST_ROWS) {
    if (first.length > second.length) second.push(first.pop()!);
    else first.push(second.pop()!);
  }
  const above = pairs(first);
  return planOf([...above, ...pairs(second)], above.length, voices, true);
}

const pairs = (singers: readonly number[]): number[][] =>
  Array.from({ length: Math.ceil(singers.length / 2) }, (_, i) => singers.slice(2 * i, 2 * i + 2));

function planOf(rows: readonly (readonly number[])[], above: number, voices: readonly Voice[], duet = false): RowPlan {
  const places: Place[] = [];
  rows.forEach((singers, row) => singers.forEach((singer, i) => {
    places[singer] = { row, side: singers.length === 1 ? 'full' : i ? 'right' : 'left', away: duet && (voices[singer] === 0) !== row < above };
  }));
  return { places, rows: rows.length, above };
}
