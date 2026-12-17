import assert from "node:assert/strict";
import { test } from "node:test";
import { fill } from "../src/format.ts";
import { BOTH, placeAt, swapped, toggled, voicesOf, withVoice } from "../src/party/singers.ts";

test("the first click takes one player alone, all of them are everyone again", () => {
  const active = [1, 2, 3];
  assert.deepEqual(toggled([], active, 2), [2]);
  assert.deepEqual(toggled([2], active, 1), [1, 2]);
  assert.deepEqual(toggled([1, 2], active, 3), []);
  // The last one out: everyone, there is always somebody who sings
  assert.deepEqual(toggled([2], active, 2), []);
  // A player who is no longer set up does not count
  assert.deepEqual(toggled([4], active, 1), [1]);
});

test("voices of a duet", () => {
  const singers = [{ playerId: 1, voice: 0 }, { playerId: 2, voice: 1 }, { playerId: 3, voice: 1 }];
  const voices = voicesOf(singers);
  assert.deepEqual(voices, { voice1: [1], voice2: [2, 3] });
  assert.deepEqual(swapped(voices), { voice1: [2, 3], voice2: [1] });
  assert.deepEqual(withVoice(voices, 3, 0), { voice1: [1, 3], voice2: [2] });
  assert.deepEqual(withVoice(voices, 2, undefined), { voice1: [1], voice2: [3] });
  // One who sings both is moved to a voice by a click, and cannot be the one who does not sing
  const alone = voicesOf([{ playerId: 1, voice: BOTH }]);
  assert.deepEqual(withVoice(alone, 1, 1), { voice1: [], voice2: [1] });
  assert.deepEqual(withVoice(alone, 1, undefined), alone);
});

test("where a dragged entry lands", () => {
  const middles = [10, 30, 50, 70];
  assert.equal(placeAt(0, middles, 2), 0);
  assert.equal(placeAt(35, middles, 0), 1);
  assert.equal(placeAt(99, middles, 0), 3);
  // On itself, above or below its middle: it stays
  assert.equal(placeAt(45, middles, 2), 2);
  assert.equal(placeAt(55, middles, 2), 2);
});

test("when a song could not be loaded", () => {
  const at = new Date(2026, 11, 5, 9, 7).getTime();
  assert.equal(fill("{0:d MMM, HH:mm}: {1}", [at, "no"], "en"), "5 Dec, 09:07: no");
  assert.equal(fill("{0:HH:mm}", [at]), "09:07");
});
