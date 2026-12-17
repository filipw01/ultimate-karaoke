/** Where the engine wasn't sure of its draft, from the song's row in the queue to the way through the problems. */
import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { openDoubts, setSong } from '@uk/editor-model';
import { draftWith } from '../demo/fakes.ts';
import { settingKeys } from '../src/host.ts';
import { LINES, chart, open, settle } from './helpers.ts';
import type { Opened } from './helpers.ts';

// The second line begins at 1600 ms
const LINE = { line: 2, start_ms: 1600, syllables: 3, low: 2, confidence: 0.1 };
const UNSUNG = { start_ms: 4000, end_ms: 10_000 };
const FOUND = {
  asked: { artist: 'Band', title: 'Song' }, found: { artist: 'Another band', title: 'Song', album: '', duration: 200, id: 1 }, same_artist: false, same_title: true,
};
const text = chart('#TAGS:Draft', ...LINES);
const queued = draftWith({
  low_confidence: { syllables: 2, share: 0.4, lines: [LINE] },
  voice: { sung_sec: 90, without_note_sec: 6, notes_without_voice: 0, longest_gap: UNSUNG },
}, FOUND);
const draft = (prepare: (o: Pick<Opened, 'engine' | 'settings'>) => void = () => {}) => open(text, o => {
  o.engine.queued = queued;
  prepare(o);
});
const kinds = ({ session }: Opened) => openDoubts(session.state.editor).map(d => d.kind);

describe('where the engine wasn\'t sure', () => {
  test('on the way of the next problem, then fine for good', async () => {
    const o = await draft();
    const { session } = o;
    assert.deepEqual(kinds(o), ['lyrics', 'unsure', 'unsung']);
    session.nextProblem();
    assert.match(o.toast()!, /^1.*3.*Another band – Song/);
    session.nextProblem();
    assert.match(o.toast()!, /^2.*3/);
    assert.equal(session.playback.playheadMs, 1600);
    session.dismissDoubt();
    assert.deepEqual(kinds(o), ['lyrics', 'unsung']);
    session.nextProblem();
    assert.match(o.toast()!, /^2.*2/);
    assert.equal(session.playback.playheadMs, 4000);
    assert.equal(session.state.saving, 'saved');

    await settle();
    const again = await draft(({ settings }) => settings.values.set(settingKeys.doubts('song'), o.settings.values.get(settingKeys.doubts('song'))!));
    assert.deepEqual(kinds(again), ['lyrics', 'unsung']);
    again.session.dismissDoubt({ all: true });
    assert.deepEqual([kinds(again), JSON.parse(again.settings.values.get(settingKeys.doubts('song'))!).length], [[], 3]);
  });

  test('marked done: there is nothing to look at any more', async () => {
    const o = await draft();
    o.session.change(editor => setSong(editor, { draft: false }));
    assert.deepEqual(kinds(o), []);
    o.session.nextProblem();
    assert.deepEqual(o.session.state.editor.lastProblem, null);
  });

  test('the text window knows whose lyrics it shows', async () => {
    const { session } = await draft();
    assert.deepEqual(session.state.lyrics, FOUND);
  });

  test('a song without a word about its quality, or one that isn\'t in the queue, shows nothing; neither does an engine that can\'t say', async () => {
    const without = await open(text, ({ engine }) => (engine.queued = { steps: [], lyrics_match: null }));
    const unknown = await open(text);
    const silent = await open(text, ({ engine }) => Object.assign(engine, { getProcessingQueue: async () => { throw new Error('Not Found'); } }));
    const odd = await open(text, ({ engine }) => Object.assign(engine, { getProcessingQueue: async () => ({}) }));
    for (const o of [without, unknown, silent, odd]) assert.deepEqual([kinds(o), o.session.state.lyrics, o.toast()], [[], null, null]);
  });
});
