/** Every text the shared packages ask for is there: they take any key, so the compiler can't tell. */
import assert from "node:assert/strict";
import { globSync, readFileSync } from "node:fs";
import { test } from "node:test";

const ROOT = new URL("../../../", import.meta.url).pathname;
const read = (path: string) => readFileSync(`${ROOT}${path}`, "utf8");
const keys = (path: string) => Object.keys(JSON.parse(read(path)) as object);

/** Where the editor keeps a choice. */
const NO_TEXTS = ["editor.voices"];

test("the texts of the packages are in the languages", () => {
  const texts = new Set(["languages/en.json", "packages/editor/languages/en.json", "packages/dj-panels/languages/en.json"].flatMap(keys));
  const groups = new Set([...texts].map((key) => key.split(".")[0]));
  const sources = globSync("packages/{game-view,dj-panels,editor}/src/**/*.{ts,tsx}", { cwd: ROOT });
  const asked = sources.flatMap((path) => [...read(path).matchAll(/["']([a-z_]+)\.([a-z0-9_]+)["']/g)].filter(([, group]) => groups.has(group!)).map(([text]) => text.slice(1, -1)));
  assert.ok(asked.length > 100);
  assert.deepEqual([...new Set(asked)].filter((key) => !texts.has(key) && !NO_TEXTS.includes(key)), []);
});
