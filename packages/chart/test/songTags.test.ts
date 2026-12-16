import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  addTags, COMMON_TAGS, isDraftTag, knownTags, matchesTagFilter, removeTag, searchText, songStatus, splitTags,
  tagsHeader, tagSuggestions,
} from '../src/songTags.ts';

test('tags are a trimmed comma list without repeats, the first spelling kept', () => {
  assert.deepEqual(splitTags(' Christmas, party ,, christmas,Love   Songs '), ['Christmas', 'party', 'Love Songs']);
  assert.deepEqual(splitTags('Kids\u200b\t, \u0000'), ['Kids']);
  assert.deepEqual(splitTags(['Party, Summer', 'party']), ['Party', 'Summer']);
  assert.deepEqual(splitTags(undefined), []);
});

test('Draft is the status, not a tag, whatever its case', () => {
  assert.deepEqual(songStatus('Christmas, DRAFT, Party'), { tags: ['Christmas', 'Party'], draft: true });
  assert.deepEqual(songStatus('Drafts'), { tags: ['Drafts'], draft: false });
  assert.deepEqual(songStatus(''), { tags: [], draft: false });
  assert.ok(isDraftTag(' draft ') && !isDraftTag('Drafty'));
});

test('the header lists Draft first, then the tags, and is empty for a done song without tags', () => {
  assert.equal(tagsHeader(['Christmas', 'draft'], true), 'Draft, Christmas');
  assert.equal(tagsHeader(['Christmas', 'Party'], false), 'Christmas, Party');
  assert.equal(tagsHeader([], false), '');
});

test('typed tags are added once, Draft is not a tag', () => {
  assert.deepEqual(addTags(['Christmas'], 'party, christmas'), { tags: ['Christmas', 'party'], draftTyped: false });
  assert.deepEqual(addTags(['Christmas'], 'Draft'), { tags: ['Christmas'], draftTyped: true });
  assert.deepEqual(removeTag(['Christmas', 'Party'], 'christmas'), ['Party']);
});

test('suggestions: the user’s tags first, then common ones, without the song’s own, filtered by what is typed', () => {
  const known = knownTags([['party', 'Draft'], ['Christmas'], [], ['Party', 'Abba hits']]);
  assert.deepEqual(known, ['Abba hits', 'Christmas', 'party']);
  const offered = tagSuggestions(known, ['christmas'], '', 50);
  assert.deepEqual(offered.slice(0, 2), ['Abba hits', 'party']);
  assert.ok(!offered.includes('Christmas') && !offered.includes('Party') && offered.includes('Halloween'));
  assert.equal(tagSuggestions(known, [], '', 50).length, known.length + COMMON_TAGS.length - 2);
  assert.deepEqual(tagSuggestions(known, [], 'LL'), ['Halloween']);
  assert.equal(tagSuggestions([], [], '').length, 12);
});

test('the song library filters by draft or by a tag, and searches tags and "draft"', () => {
  const draft = { title: 'Last Christmas', tags: ['Christmas'], draft: true, bpm: '300' };
  const done = { title: 'Song', tags: ['Party'], draft: false };
  assert.deepEqual([draft, done].filter(song => matchesTagFilter(song, 'draft')), [draft]);
  assert.deepEqual([draft, done].filter(song => matchesTagFilter(song, 'tag:party')), [done]);
  assert.equal([draft, done].filter(song => matchesTagFilter(song, '')).length, 2);
  assert.ok(searchText(draft).includes('draft') && searchText(draft).includes('christmas'));
  assert.ok(!searchText(done).includes('false') && !searchText(done).includes('draft'));
});
