import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { runInThisContext } from 'node:vm';

type Row = [id: string, title: string, artist: string];
interface Search { index(songs: Row[]): void; find(songs: Row[], query: string, scope: string): Row[] }
interface Table { songs: { artist: string; title: string }[]; searches: { search: string; in: string; found: string[] }[] }

const read = (path: string) => readFileSync(new URL(`../../../${path}`, import.meta.url), 'utf8');

/** crates/uk-core/tests/core/songs/song_search_tests.rs reads the same table: the phones and the TV find the same songs in the same order. */
test("the songbook's pages search as the core does, the best hits first", () => {
  const search = runInThisContext(`${read('crates/uk-songbook/pages/songbook-search.js')}; SongSearch`) as Search;
  const table = JSON.parse(read('fixtures/song-search.json')) as Table;
  const songs = table.songs.map(({ artist, title }, i): Row => [String(i), title, artist]);
  search.index(songs);
  assert.ok(table.searches.length > 20);
  for (const one of table.searches) {
    const found = search.find(songs, one.search, one.in).map(([, title, artist]) => `${artist} – ${title}`);
    assert.deepEqual(found, one.found, `"${one.search}" in ${one.in}`);
  }
});
