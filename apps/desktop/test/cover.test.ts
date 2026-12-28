import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { test } from "node:test";
import { fitOf, patternOf } from "../src/tv/cover-look.ts";

/** The phone page's own functions, out of its script. */
const phone = () => {
  const script = readFileSync(resolve(import.meta.dirname, "../../../crates/uk-songbook/pages/sofa/songs.js"), "utf8");
  const part = (from: string, to: string) => {
    const at = script.indexOf(from);
    const end = script.indexOf(to, at);
    assert.ok(at >= 0 && end > at, `songs.js has ${from}`);
    return script.slice(at, end);
  };
  return new Function(`${part("const HUES", "/** The cover of a catalog row")}; return { hueOf, initialsOf };`)() as {
    hueOf: (artist: string) => number;
    initialsOf: (artist: string) => string;
  };
};

test("a song without a cover has the colour and initials it has on the phones", () => {
  const { hueOf, initialsOf } = phone();
  for (const artist of ["Queen", "ABBA", "Mara Quill & Joe Tandy", "Żółć Łąka", "  ", "2 Plus 1", "Aleksander z Nowego Dworu"]) {
    const here = patternOf("A title", artist);
    assert.deepEqual([here.hue, here.initials], [hueOf(artist), initialsOf(artist)], artist);
  }
});

test("its rings start in one of the four corners, the same for the same title", () => {
  assert.deepEqual(patternOf("Waterloo", "ABBA"), patternOf("Waterloo", "ABBA"));
  const corners = new Set(["a", "b", "c", "d"].map((title) => patternOf(title, "X")).map(({ x, y }) => `${x} ${y}`));
  assert.equal(corners.size, 4);
});

test("a picture stands whole and at most twice its size; nearly square fills the square", () => {
  assert.deepEqual(fitOf(640, 640), { ratio: 1, mostWide: 1280, isSquare: true });
  assert.deepEqual(fitOf(200, 198), { ratio: 1, mostWide: 400, isSquare: true });
  assert.deepEqual(fitOf(400, 300), { ratio: 4 / 3, mostWide: 800, isSquare: false });
  assert.deepEqual(fitOf(300, 600), { ratio: 0.5, mostWide: 600, isSquare: false });
});
