import { test } from 'node:test';
import assert from 'node:assert/strict';
import { doubtsOf, doubtsOfSong } from '../src/index.ts';
import type { LyricsMatch, Quality, QueueStep } from '../src/index.ts';

const SURE: Quality = {
  syllables: 200, notes: 210, game_notes: 190, methods: { ctc: 1 },
  low_confidence: { syllables: 0, share: 0, lines: [] },
  lines: { count: 30, median: 7, longest: 12, long: [] },
  voice: { sung_sec: 90, without_note_sec: 3, notes_without_voice: 0, longest_gap: { start_ms: 60_000, end_ms: 63_000 } },
  tempo: { song_bpm: 120, chart_bpm: 480, chart_factor: 1, refined: false, heard: [120, 121, 60], halved: 0, doubled: 1 },
};
const line = (number: number, syllables: number, low: number) => ({ line: number, start_ms: number * 4000, syllables, low, confidence: 0.2 });
const MATCH: LyricsMatch = {
  asked: { artist: 'Queen', title: 'One' }, found: { artist: 'Queens', title: 'One (Live)', album: '', duration: 200, id: 7 }, same_artist: false, same_title: false,
};

test('a draft the engine is sure of has none, and neither has a chart without quality notes', () => {
  assert.deepEqual([doubtsOf(SURE), doubtsOf(undefined), doubtsOf(null, { ...MATCH, same_artist: true, same_title: true })], [[], [], []]);
});

test('a line counts from 40 % of unsure syllables on', () => {
  const quality = { ...SURE, low_confidence: { syllables: 7, share: 0.04, lines: [line(2, 10, 3), line(3, 10, 4), line(9, 3, 3)] } };
  assert.deepEqual(doubtsOf(quality), [{ kind: 'unsure', line: 3, startMs: 12_000 }, { kind: 'unsure', line: 9, startMs: 36_000 }]);
});

test('a long line counts once, with the missing notes in song order', () => {
  const quality: Quality = {
    ...SURE,
    low_confidence: { syllables: 60, share: 0.3, lines: [line(20, 40, 40), line(21, 4, 4)] },
    lines: { ...SURE.lines, longest: 40, long: [{ line: 20, start_ms: 80_000, syllables: 40 }] },
    voice: { ...SURE.voice, longest_gap: { start_ms: 20_000, end_ms: 25_000 } },
  };
  assert.deepEqual(doubtsOf(quality), [
    { kind: 'unsung', startMs: 20_000, endMs: 25_000 }, { kind: 'long', line: 20, startMs: 80_000, syllables: 40 }, { kind: 'unsure', line: 21, startMs: 84_000 },
  ]);
});

test('a tempo counts when half of the trackers heard another one', () => {
  const tempo = (heard: number[] | null, halved: number | null, doubled: number | null) =>
    doubtsOf({ ...SURE, tempo: { ...SURE.tempo, heard, halved, doubled } });
  assert.deepEqual(tempo([60, 61, 120], 0, 2), [{ kind: 'tempo', bpm: 480 }]);
  assert.deepEqual(tempo([190, 60], 1, 1), [{ kind: 'tempo', bpm: 480 }]);
  assert.deepEqual([tempo(null, null, null), tempo([], 0, 0)], [[], []]);
});

test('a song of the queue: its write step and whose lyrics it has', () => {
  const write = { step: 'write', state: 'done', settings: {}, reused: false, seconds: 1, error: null, quality: SURE } as QueueStep;
  assert.deepEqual(doubtsOfSong({ steps: [write], lyrics_match: MATCH }), [{ kind: 'lyrics', artist: 'Queens', title: 'One (Live)' }]);
  assert.deepEqual(doubtsOfSong({ steps: [], lyrics_match: { ...MATCH, same_artist: true } }), [{ kind: 'lyrics', artist: 'Queens', title: 'One (Live)' }]);
  // An engine from before it had these
  assert.deepEqual(doubtsOfSong({ steps: [] } as never), []);
});
