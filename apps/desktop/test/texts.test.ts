/** Every text that the shared packages and the Rust crates ask for is there: they take any key, so no compiler can tell. */
import assert from "node:assert/strict";
import { globSync, readFileSync } from "node:fs";
import { test } from "node:test";

const ROOT = new URL("../../../", import.meta.url).pathname;
const read = (path: string) => readFileSync(`${ROOT}${path}`, "utf8");
const keys = (path: string) => Object.keys(JSON.parse(read(path)) as object);

const TEXTS = new Set(
  [
    "languages/en.json",
    "packages/editor/languages/en.json",
    "packages/sofa/languages/en.json",
    "packages/game-view/languages/en.json",
    "packages/creator-panels/languages/en.json",
  ].flatMap(keys),
);
const missing = (asked: readonly string[]) => [...new Set(asked)].filter((key) => !TEXTS.has(key) && !NO_TEXTS.includes(key));
/** Where the editor keeps a choice. */
const NO_TEXTS = ["editor.voices", "editor.panels"];

test("the texts of the packages are in the languages", () => {
  const groups = new Set([...TEXTS].map((key) => key.split(".")[0]));
  const sources = globSync("packages/{game-view,sofa,editor,creator-panels}/{src,demo}/**/*.{ts,tsx}", { cwd: ROOT });
  const asked = sources.flatMap((path) =>
    [...read(path).matchAll(/["']([a-z_]+)\.([a-z0-9_]+)["']/g)]
      .filter(([, group]) => groups.has(group!))
      .map(([text]) => text.slice(1, -1)),
  );
  assert.ok(asked.length > 100);
  const expanded = asked.flatMap((key) => (key === "result.rank" ? Array.from({ length: 9 }, (_, i) => key + i) : key));
  assert.deepEqual(missing(expanded), []);
});

test("the texts of the crates are in the languages", () => {
  const sources = globSync(["crates/*/src/**/*.rs", "apps/desktop/src-tauri/src/**/*.rs"], { cwd: ROOT });
  const asked = sources.flatMap((path) => [...read(path).matchAll(/text::(?:get|format)\(\s*"([^"]+)"/g)].map(([, key]) => key!));
  assert.ok(asked.length > 100);
  assert.deepEqual(missing(asked), []);
});

test("in Polish no noun stands behind a number that changes, unless all three forms are there", () => {
  const nouns =
    /\{\d[^}]*\}\)? (piosen|nut|wers|sylab|plik|grac|głos|mikrofon|ocen|zamówie|tekst|częś|projekt|kopi|raport|próg|prób|monitor|ekran|utwor|uderze|minut|sekund|godzin|punkt|gwiazd)/i;
  const wrong = ["languages", ...globSync("packages/*/languages", { cwd: ROOT })].flatMap((folder) => {
    const texts = JSON.parse(read(`${folder}/pl.json`)) as Record<string, string>;
    const hasAllForms = (key: string) => {
      const base = key.replace(/_(one|few)$/, "");
      return [base, `${base}_one`, `${base}_few`].every((form) => form in texts);
    };
    return Object.entries(texts)
      .filter(([key, text]) => nouns.test(text) && !hasAllForms(key))
      .map(([key]) => key);
  });
  assert.deepEqual(wrong, []);
});

import { usedTexts } from "./used-texts.ts";

test("every app text has a reader in the desktop, a crate, a package or the phone page", () => {
  // The phone's own test checks its sofa.*, eight.* and phone.* keys including generated Room labels.
  const used = usedTexts();
  for (const lang of ["en", "pl"]) {
    const unused = keys(`languages/${lang}.json`).filter((key) => !/^(sofa|eight|phone)\./.test(key) && !used.has(key));
    assert.deepEqual(unused, []);
  }
});

test("the Polish texts say in Polish what the English ones say with a mixer's words", () => {
  const english = /\b(GAIN|GATE|MIX|LATENCY|Instrumental|Game Player|Songbook|preview output)\b|(?<!Ultrastar )\bDJ\b/;
  const wrong = ["languages", ...globSync("packages/*/languages", { cwd: ROOT })].flatMap((folder) =>
    Object.entries(JSON.parse(read(`${folder}/pl.json`)) as Record<string, string>)
      .filter(([, text]) => english.test(text))
      .map(([key]) => `${folder}: ${key}`),
  );
  assert.deepEqual(wrong, []);
});
