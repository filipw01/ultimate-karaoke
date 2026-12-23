import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";
import type { FilterChoices, LibraryQuery, SongSource } from "../src/bindings.ts";
import { fill, minutes, songsReady } from "../src/format.ts";
import { latestOnly } from "../src/latest.ts";
import { gridTemplate, leastWidth, shownColumns, sortedBy, toggled } from "../src/library/columns.ts";
import { NO_FILTERS, hasFilters, ratingOptions, sourceIdsOf, sourceOptions, tagOptions } from "../src/library/filters.ts";
import { ROW_HEIGHT, firstRow, moved, rowOfSlot, scrollToShow, slotCount } from "../src/library/window.ts";
import { type KeyPress, actionOf } from "../src/shortcuts.ts";
import { lookUp } from "../src/texts.ts";

test("placeholders are filled as .NET does", () => {
  assert.equal(fill("{0:N0} of {1:N0}", [28804, 1200000]), "28,804 of 1,200,000");
  assert.equal(fill("{0:N0}", [28804], "de"), "28.804");
  assert.equal(fill("{1} sur {0}", [2, "x"]), "x sur 2");
  assert.equal(fill("{0:F1} {0:0.#} {1:0.#} {0:0}", [2.53, 2]), "2.5 2.5 2 3");
  assert.equal(fill("{{0}} {3} {", ["a"]), "{0} {3} {");
  assert.equal(fill(String.raw`{0:m\:ss}, {1:d MMM yyyy}`, [83.4, new Date(2026, 11, 10).getTime()]), "1:23, 10 Dec 2026");
});

/** Every form the language files use: a new one there must be taught to `fill`. */
test("no placeholder of the language files is unknown", () => {
  const folder = new URL("../../../languages/", import.meta.url);
  const forms = new Set<string>();
  for (const file of readdirSync(folder)) {
    const texts = Object.values<string>(JSON.parse(readFileSync(new URL(file, folder), "utf8")));
    for (const [, form] of texts.join("\n").matchAll(/\{\d+:([^}]+)\}/g)) forms.add(form!);
  }
  const unknown = [...forms].filter((form) => fill(`{0:${form}}`, [1234.56]) === "1234.56");
  assert.deepEqual(unknown, []);
});

test("a missing key is seen", () => {
  const texts = { language: "pl", texts: { "tv.mics": "Mikrofony" } };
  assert.equal(lookUp(texts, "tv.mics"), "Mikrofony");
  assert.equal(lookUp(texts, "tv.next_song"), "⟦tv.next_song⟧");
  // Before the first texts are there: nothing, not brackets
  assert.equal(lookUp(undefined, "tv.mics"), "");
});

test("minutes", () => {
  assert.deepEqual([0, 59.9, 60, 3725].map(minutes), ["0:00", "0:59", "1:00", "62:05"]);
});

test("only the newest question is asked again", async () => {
  let now = 0;
  const asked: number[] = [];
  const errors: unknown[] = [];
  const ask = latestOnly(
    async () => {
      const question = now;
      asked.push(question);
      await new Promise((r) => setTimeout(r, 5));
      if (question === 4) throw new Error("four");
    },
    (e) => errors.push(e),
  );
  for (now = 1; now < 4; now++) void ask();
  await ask();
  assert.deepEqual(asked, [1, 4]);
  assert.equal(errors.length, 1);
  now = 5;
  await ask();
  assert.deepEqual(asked, [1, 4, 5]);
});

const key = (key: string, more: Partial<KeyPress> = {}): KeyPress => ({
  key, code: "", repeat: false, isComposing: false, keyCode: 0, ctrlKey: false, metaKey: false, altKey: false, shiftKey: false, ...more,
});

test("shortcuts", () => {
  assert.deepEqual(actionOf(key("/"), "page"), { do: "search" });
  assert.deepEqual(actionOf(key("f", { ctrlKey: true }), "text"), { do: "search" });
  assert.deepEqual(actionOf(key("Q"), "page"), undefined);
  assert.deepEqual(actionOf(key("3"), "page"), { do: "panel", number: 3 });
  assert.deepEqual(actionOf(key("Escape"), "text"), { do: "close" });
  assert.equal(actionOf(key("q"), "text"), undefined, "a letter in a field is a letter");
  assert.equal(actionOf(key("q", { ctrlKey: true }), "page"), undefined, "Ctrl+Q is the system's");
});

test("shortcuts: the four rules", () => {
  assert.equal(actionOf(key("q", { repeat: true }), "page"), undefined, "held down");
  assert.deepEqual(actionOf(key("ArrowDown", { repeat: true }), "page"), { do: "move", by: 1 }, "but arrows go on");
  assert.equal(actionOf(key("q", { isComposing: true }), "page"), undefined);
  assert.equal(actionOf(key("Process", { keyCode: 229 }), "page"), undefined);
  assert.equal(actionOf(key("Enter"), "button"), undefined, "Enter presses the focused button");
});

test("the game takes Ctrl and the old preview keys are free", () => {
  assert.deepEqual(actionOf(key("p", { ctrlKey: true }), "text"), { do: "play" }, "also while typing");
  assert.deepEqual(actionOf(key("E", { metaKey: true }), "page"), { do: "stop" });
  assert.equal(actionOf(key("s", { ctrlKey: true }), "page"), undefined, "no start view of a DJ");
  assert.equal(actionOf(key("g", { ctrlKey: true }), "page"), undefined, "no get-ready view of a DJ");
  assert.deepEqual(actionOf(key("ArrowUp", { ctrlKey: true, repeat: true }), "page"), { do: "volume", of: "Game", up: true });
  assert.deepEqual(actionOf(key("ArrowRight", { ctrlKey: true }), "page"), { do: "skipForward" });
  assert.deepEqual(actionOf(key("ArrowRight", { ctrlKey: true, shiftKey: true }), "page"), { do: "skipToLyrics" });
  assert.equal(actionOf(key("ArrowRight", { ctrlKey: true }), "text"), undefined, "there it moves the cursor");
  assert.deepEqual(actionOf(key(" "), "button"), undefined);
  assert.equal(actionOf(key(" "), "text"), undefined);
  assert.deepEqual(actionOf(key("Q", { shiftKey: true }), "page"), undefined);
  assert.deepEqual(actionOf(key("ArrowDown", { shiftKey: true }), "page"), undefined);
});

test("shortcuts on other keyboards", () => {
  assert.deepEqual(actionOf(key("?", { shiftKey: true, code: "Minus" }), "page"), { do: "shortcuts" }, "German");
  assert.deepEqual(actionOf(key("1", { shiftKey: true, code: "Digit1" }), "page"), { do: "panel", number: 1 }, "French with Shift");
  assert.deepEqual(actionOf(key("ш", { code: "KeyI" }), "page"), { do: "details" }, "Russian");
  assert.deepEqual(actionOf(key("&", { code: "Digit1" }), "page"), { do: "panel", number: 1 }, "French");
  assert.deepEqual(actionOf(key("i", { code: "KeyA" }), "page"), { do: "details" }, "French: the letter counts, not its place");
});

test("columns keep the table's order", () => {
  const columns = shownColumns(["Media", "Artist"]);
  assert.deepEqual(columns, ["Title", "Artist", "Media"]);
  assert.equal(gridTemplate(columns), "minmax(180px, 3fr) minmax(140px, 2fr) 60px 36px");
  assert.equal(leastWidth(columns), 180 + 140 + 60 + 36 + 32);
  assert.deepEqual(toggled(["Artist", "Year"], "Artist"), ["Year"]);
  assert.deepEqual(toggled(["Year"], "Bpm"), ["Year", "Bpm"]);
});

test("a second click on a header turns the order round", () => {
  const first = sortedBy({ sortBy: "Artist", descending: true }, "Year");
  assert.deepEqual(first, { sortBy: "Year", descending: false });
  assert.deepEqual(sortedBy(first, "Year"), { sortBy: "Year", descending: true });
});

test("every row of the window has exactly one slot, and keeps it", () => {
  const slots = slotCount(800);
  for (const top of [0, 10, 344, 345, 12345, 1_290_000]) {
    const first = firstRow(top);
    const rows = Array.from({ length: slots }, (_, s) => rowOfSlot(s, first, slots)).sort((a, b) => a - b);
    assert.deepEqual(rows, Array.from({ length: slots }, (_, i) => first + i));
    assert.ok(first * ROW_HEIGHT <= top && (first + slots) * ROW_HEIGHT >= top + 800, "no gap at the edges");
  }
  assert.equal(rowOfSlot(3, 3, 20), rowOfSlot(3, 0, 20));
});

test("the chosen row is scrolled into view, below the header", () => {
  assert.equal(scrollToShow(5, 0, 600, 36), undefined);
  assert.equal(scrollToShow(5, 400, 600, 36), 5 * ROW_HEIGHT);
  assert.equal(scrollToShow(20, 0, 600, 36), 21 * ROW_HEIGHT - 600 + 36);
});

test("moving stays in the list", () => {
  assert.equal(moved(-1, 1, 10), 0);
  assert.equal(moved(-1, -1, 10), 9);
  assert.equal(moved(9, 1, 10), 9);
  assert.equal(moved(3, Infinity, 10), 9);
  assert.equal(moved(3, -Infinity, 10), 0);
  assert.equal(moved(3, 1, 0), -1);
});

const t = (key: string, ...args: (string | number)[]) => [key, ...args].join(" ");
const NONE: FilterChoices = {
  ratings: [], ratingTotal: 0, languages: [], languageTotal: 0, genres: [], genreTotal: 0, decades: [], decadeTotal: 0, tags: [], tagTotal: 0, sources: [], sourceTotal: 0,
};
const folder = (id: string, more: Partial<SongSource> = {}): SongSource => ({
  id, label: id.toUpperCase(), path: `/${id}`, enabled: true, available: true, songs: 1, ...more,
});

test("filters: drafts first, empty entries faded", () => {
  const tags = [{ value: "Christmas", count: 0 }, { value: "draft", count: 3 }];
  const options = tagOptions({ ...NONE, tags, tagTotal: 9 }, t);
  assert.deepEqual(options.map((o) => [o.value, o.label, o.opacity]), [
    ["", "library.filter_tags", undefined], ["draft", "library.filter_drafts", undefined], ["Christmas", "Christmas", 0.4],
  ]);
  const ratings = ratingOptions({ ...NONE, ratings: [{ value: "Duets", count: 1 }, { value: "Stars2", count: 0 }] }, t);
  assert.deepEqual(ratings.map((o) => o.label), ["library.filter_rating", "library.filter_duets", "★★"]);
});

test("filters: sources", () => {
  const sources = [folder("a"), folder("b", { available: false }), folder("c", { enabled: false }), folder("usdb", { path: null })];
  const options = sourceOptions({ ...NONE, sources: [{ value: "a", count: 2 }, { value: "b", count: 3 }], sourceTotal: 5 }, sources, t);
  assert.deepEqual(options.map((o) => [o.value, o.count, o.opacity]), [
    ["", 5, undefined], ["local", 5, undefined], ["a", 2, undefined], ["b", 3, 0.45], ["usdb", 0, 0.4],
  ]);
  assert.deepEqual(sourceIdsOf("local", sources), ["a", "b", "c"]);
  assert.deepEqual(sourceIdsOf("a", sources), ["a"]);
  assert.equal(sourceIdsOf("", sources), null);
  assert.equal(sourceOptions(NONE, [folder("a")], t).some((o) => o.value === "local"), false, "one folder needs no group");
});

test("filters: what counts as set", () => {
  const query: LibraryQuery = { ...NO_FILTERS, searchIn: "All", creator: null, sortBy: "Artist", descending: true };
  assert.equal(hasFilters(query), false, "the order is not a filter");
  assert.equal(hasFilters({ ...query, genre: "Pop" }), true);
  assert.equal(hasFilters({ ...query, decade: 1980 }), true);
});

test("ready songs agree with English and Polish counts",()=>{
  const counts=[0,1,2,12,22,101];
  assert.deepEqual(counts.map(n=>songsReady(n,"en")),["tv.songs_ready","tv.songs_one","tv.songs_ready","tv.songs_ready","tv.songs_ready","tv.songs_ready"]);
  assert.deepEqual(counts.map(n=>songsReady(n,"pl")),["tv.songs_ready","tv.songs_one","tv.songs_few","tv.songs_ready","tv.songs_few","tv.songs_ready"]);
});
