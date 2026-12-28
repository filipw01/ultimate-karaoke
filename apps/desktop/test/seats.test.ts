import assert from "node:assert/strict";
import { test } from "node:test";
import type { FloorTake_Deserialize as FloorTake } from "../src/bindings.ts";
import { firstNames, seats } from "../src/tv/seats.ts";

const take = (mic: number | null, voice: number | null = null) => ({ mic, voice, heard: false }) as FloorTake;
const shown = (list: { take: FloorTake; isFull: boolean; isAway: boolean }[]) =>
  list.map(({ take: { mic }, isFull, isAway }) => `${mic}${isFull ? " full" : ""}${isAway ? " away" : ""}`);

test("up to four singers have no seats: they stand as always", () => {
  assert.equal(seats([1, 2, 3, 4].map((mic) => take(mic))), undefined);
  assert.equal(seats([...[1, 2, 3, 4].map((mic) => take(mic)), take(null)]), undefined, "one without a microphone does not sing");
});

test("from five in the order of the microphones, not of the singers", () => {
  const found = seats([take(7), take(2), take(null), take(1), take(4), take(3)])!;
  assert.deepEqual([...shown(found.above), ...shown(found.below)], ["1", "2", "3", "4", "7 full"]);
  assert.equal(found.isDuet, false);
  assert.equal(found.without.length, 1);
});

test("a duet: the first voice above, and five to three has one on the other side", () => {
  const found = seats([0, 0, 0, 0, 0, 1, 1, 1].map((voice, i) => take(i + 1, voice)))!;
  assert.equal(found.isDuet, true);
  assert.deepEqual(shown(found.above), ["1", "2", "3", "4"]);
  assert.deepEqual(shown(found.below), ["6", "7", "8", "5 away"]);
});

test("a duet nobody sings the second voice of is no duet", () => {
  assert.equal(seats([1, 2, 3, 4, 5].map((mic) => take(mic, 0)))!.isDuet, false);
});

test("three names and how many more, but never one more", () => {
  assert.deepEqual(firstNames([]), { names: "", more: 0 });
  assert.deepEqual(firstNames(["A", "B", "C", "D"]), { names: "A, B, C, D", more: 0 });
  assert.deepEqual(firstNames(["A", "B", "C", "D", "E"]), { names: "A, B, C", more: 2 });
});
