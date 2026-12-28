/** Where five singers and more stand between the songs: as their lanes will while they sing. */
import { PAIRS_FROM, rowPlan } from "@uk/game-view";
import type { FloorTake_Deserialize as FloorTake } from "../bindings";

export interface Seat {
  readonly take: FloorTake;
  /** So many stand in the row: one, two or three. */
  readonly of: number;
}

/** From five singers with a microphone on they stand as their lanes will: the upper rows, and the lower ones. */
export function seats(lanes: readonly FloorTake[]): { above: Seat[]; below: Seat[]; isDuet: boolean; without: FloorTake[] } | undefined {
  const singing = lanes.filter((take) => take.mic != null).sort((a, b) => a.mic! - b.mic!);
  if (singing.length < PAIRS_FROM) return undefined;
  const plan = rowPlan(singing.map((take) => take.voice));
  const all = plan.places
    .map((place, i) => ({ take: singing[i]!, place }))
    .sort((a, b) => a.place.row - b.place.row || a.place.column - b.place.column);
  const those = (isAbove: boolean) => all.filter(({ place }) => place.row < plan.above === isAbove).map(({ take, place }) => ({ take, of: place.of }));
  return { above: those(true), below: those(false), without: lanes.filter((take) => take.mic == null), isDuet: plan.apart };
}

/** Up to four: the cards as the microphones are, and in a duet the first voice's before the second's. */
export function byVoice(lanes: readonly FloorTake[]): readonly FloorTake[] {
  if (!rowPlan(lanes.map((take) => take.voice)).apart) return lanes;
  return [...lanes].sort((a, b) => (a.voice ?? 0) - (b.voice ?? 0));
}

const NAMED = 3;

/** So many names that a line holds them, and how many are left. One left is named too: "and 1 more" is no shorter. */
export function firstNames(all: readonly string[]): { names: string; more: number } {
  const more = all.length - NAMED;
  return more > 1 ? { names: all.slice(0, NAMED).join(", "), more } : { names: all.join(", "), more: 0 };
}
