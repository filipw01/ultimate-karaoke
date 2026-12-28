import assert from "node:assert/strict";
import { test } from "node:test";
import type { FloorTake_Deserialize as FloorTake } from "../src/bindings.ts";
import { byVoice, firstNames, seats } from "../src/tv/seats.ts";

const take = (mic: number | null, voice: number | null = null) => ({ mic, voice, heard: false }) as FloorTake;
/** A seat as its microphone, and how many stand in its row. */
const shown = (list: { take: FloorTake; of: number }[]) => list.map(({ take: { mic }, of }) => `${mic}/${of}`);

test("up to four singers have no seats: they stand as always", () => {
  assert.equal(seats([1, 2, 3, 4].map((mic) => take(mic))), undefined);
  assert.equal(seats([...[1, 2, 3, 4].map((mic) => take(mic)), take(null)]), undefined, "one without a microphone does not sing");
});

test("a duet's cards up to four: the first voice's first, each voice as the microphones are; otherwise as they came", () => {
  const mics = (lanes: readonly FloorTake[]) => lanes.map((lane) => lane.mic);
  assert.deepEqual(mics(byVoice([take(1, 1), take(2, 0), take(3, 1), take(4, 0)])), [2, 4, 1, 3]);
  assert.deepEqual(mics(byVoice([take(1, 1), take(2, 1)])), [1, 2], "everybody took the same one");
  assert.deepEqual(mics(byVoice([take(1), take(2)])), [1, 2]);
});

test("from five in the order of the microphones, not of the singers", () => {
  const found = seats([take(7), take(2), take(null), take(1), take(4), take(3)])!;
  assert.deepEqual([...shown(found.above), ...shown(found.below)], ["1/2", "2/2", "3/2", "4/2", "7/1"]);
  assert.equal(found.isDuet, false);
  assert.equal(found.without.length, 1);
});

test("a duet: each voice on its own side, five to three in rows of three, two, one and two", () => {
  const found = seats([0, 0, 0, 0, 0, 1, 1, 1].map((voice, i) => take(i + 1, voice)))!;
  assert.equal(found.isDuet, true);
  assert.deepEqual(shown(found.above), ["1/3", "2/3", "3/3", "4/2", "5/2"]);
  assert.deepEqual(shown(found.below), ["6/1", "7/2", "8/2"]);
});

test("a duet nobody sings the second voice of is no duet", () => {
  assert.equal(seats([1, 2, 3, 4, 5].map((mic) => take(mic, 0)))!.isDuet, false);
});

test("three names and how many more, but never one more", () => {
  assert.deepEqual(firstNames([]), { names: "", more: 0 });
  assert.deepEqual(firstNames(["A", "B", "C", "D"]), { names: "A, B, C, D", more: 0 });
  assert.deepEqual(firstNames(["A", "B", "C", "D", "E"]), { names: "A, B, C", more: 2 });
});
