import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import type { EditorData, EngineClient, GeneratedSegment, VibratoSuggestion, VocalEdit } from '@uk/engine-client';
import {
  addFlag, applyChartText, chartText, flagsJson, markLocalSaved, markSaved, moveNotes, openChart, pickDownbeat, replaceRange,
  resetDownbeat, saveRequest, setEnd, setGap, setLoop, setMetronome, setSessionNotes, setSong, setSongDuration, setStart,
  splitByPitch, undo, unsaved,
} from '../src/index.ts';
import type { AudioEdit, EditorFile, EditorState } from '../src/index.ts';
import { notice, open, select, selected, show, steps } from './helpers.ts';

const solo = open([': 0 4 60 Hel', ': 4 4 62 lo_', '- 9 11', '* 10 4 64 world_']);
const headersOf = (state: EditorState) => saveRequest(state).extraHeaders.map(h => `${h.key}:${h.value}`);

test('fits the engine client\'s types', () => {
  const load = (data: EditorData) => openChart(data satisfies EditorFile);
  const save = (client: Pick<EngineClient, 'saveEditorState'>) => {
    const { notes, bpm, gapMs, extraHeaders, cleanupSegments } = saveRequest(solo);
    return client.saveEditorState('id', notes, bpm, gapMs, extraHeaders, cleanupSegments);
  };
  const others = (part: GeneratedSegment, vibrato: VibratoSuggestion, edits: AudioEdit[]) => [
    replaceRange(solo, { startMs: 0, endMs: 1 }, part), splitByPitch(solo, vibrato.segments), edits satisfies VocalEdit[],
  ];
  assert.deepEqual([load, save, others].map(f => typeof f), Array(3).fill('function')); // the compiler checks them
});

describe('opening', () => {
  test('notes, headers, START, END and what belongs to the song', () => {
    const state = open([': 0 4 60 a'], {
      headers: ['#LANGUAGE:English', '#LANGUAGE: Italian', '#START:1,5', '#END:5000', '#YEAR:1999', '#tags: Draft, Party', '#TAGS:other',
        '#VIDEO:v=a:b,co=c', '##VIDEO:x', '#', '#nonsense'],
      audio_duration: 12.5,
    });
    assert.deepEqual(state.song, { title: 'Song', artist: 'Band', language: 'English, Italian', tags: ['Party'], draft: true });
    assert.deepEqual([state.chart.startSec, state.chart.endMs, state.songDurationSec], [1.5, 5000, 12.5]);
    assert.deepEqual(state.chart.headers, [
      { key: 'YEAR', value: '1999' }, { key: 'VIDEO', value: 'v=a:b,co=c' }, { key: '#VIDEO', value: 'x' },
    ]);
    assert.deepEqual([unsaved(state), steps(state), state.activeSinger], [{ chart: false, local: false }, 0, 1]);
  });

  test('START and END of 0 or without sense count as not set', () => {
    for (const value of ['0', '-1', 'x', '']) {
      const state = open([], { headers: [`#START:${value}`, `#END:${value}`] });
      assert.deepEqual([state.chart.startSec, state.chart.endMs], [null, null]);
    }
  });

  test('the downbeat: anchor (0 too), time signature, speed', () => {
    const metronome = (...headers: string[]) => open([], { headers }).chart.metronome;
    assert.deepEqual(metronome('#METRONOMEANCHOR:0', '#METRONOMEIG:6/8', '#METRONOMESPEED:0.5'),
      { anchorBeat: 0, numerator: 6, denominator: 8, speed: 0.5 });
    assert.deepEqual(metronome('#METRONOMEANCHOR:7'), { anchorBeat: 7, numerator: 4, denominator: 4, speed: 1 });
    assert.deepEqual(metronome('#METRONOMEIG:6/8'), { anchorBeat: null, numerator: 4, denominator: 4, speed: 1 });
    assert.equal(open([]).chart.downbeatOffsetMs, null);
    assert.equal(open([], { headers: ['#DOWNBEATOFFSET:0'] }).chart.downbeatOffsetMs, 0);
  });

  test('flags and session notes the app kept; ids never meet', () => {
    const flags = JSON.stringify({ flags: [{ id: 0, beat: 99, timeMs: 1350 }, { id: 1, beat: 4 }, null, { beat: 'x' }], counter: 3 });
    const state = open([': 0 4 60 a'], { local: { flags, sessionNotes: 'hello' }, cleanup_segments: [{ start_ms: 0, end_ms: 100 }] });
    assert.deepEqual(state.flags, [{ id: 2, beat: 7, timeMs: 1350 }, { id: 3, beat: 4, timeMs: 1200 }]);
    assert.deepEqual([state.sessionNotes, state.chart.cleanup[0]?.id, state.nextId], ['hello', 1, 4]);
    assert.deepEqual(open([': 0 4 60 a'], { local: { flags: flagsJson(state) } }).flags.map(f => f.timeMs), [1350, 1200]);
    for (const broken of ['{', 'null', '{"flags":3}', '']) assert.deepEqual(open([], { local: { flags: broken } }).flags, []);
  });

  test('a recording from before its range was kept', () => {
    const cleanup_segments = [{ start_ms: 0, end_ms: 100 }];
    assert.equal(open([], { cleanup_segments, has_vocal_splice: true }).chart.cleanup[0]?.recorded, true);
    assert.equal(open([], { cleanup_segments }).chart.cleanup[0]?.recorded, false);
  });

  test('the song\'s length may come later', () => {
    assert.equal(setSongDuration(solo, 3).songDurationSec, 3);
    assert.equal(setSongDuration(solo, 0), solo);
  });
});

describe('saving', () => {
  test('notes and line breaks, BPM, GAP', () => {
    const { notes, bpm, gapMs } = saveRequest(solo);
    assert.deepEqual([bpm, gapMs, notes[2]], [300, 1000, { type: 'break', startBeat: 9 }]);
    assert.deepEqual(notes[3], {
      startBeat: 10, duration: 4, pitch: 64, syllable: 'world ', isRap: false, isGolden: true, isFreestyle: false,
    });
    const duet = saveRequest(open(['P1', ': 0 4 60 a', 'P2', ': 2 4 72 b']));
    assert.deepEqual(duet.notes.map(n => n.singer), [1, 2]);
  });

  test('headers: START, END and the downbeat only if they are set', () => {
    assert.deepEqual(headersOf(solo), []);
    const marked = setMetronome(pickDownbeat(setEnd(setStart(solo, 0.12345), 5000), 4), { numerator: 3 });
    assert.deepEqual(headersOf(marked),
      ['START:0.123', 'END:5000', 'DOWNBEATOFFSET:1200', 'METRONOMEANCHOR:4', 'METRONOMEIG:3/4', 'METRONOMESPEED:1']);
    assert.deepEqual(headersOf(resetDownbeat(marked)), ['START:0.123', 'END:5000']);
  });

  test('a downbeat between two beats keeps its place', () => {
    const state = setGap(pickDownbeat(open([': 0 4 60 a'], { bpm: 287 }), 3), 2);
    const anchor = Number(headersOf(state).find(h => h.startsWith('METRONOMEANCHOR'))?.split(':')[1]);
    assert.ok(Math.abs(anchor - 1) < 0.02);
  });

  test('cleanup ranges', () => {
    const cleanup_segments = [{ start_ms: 100, end_ms: 300, patched: true }, { start_ms: 500, end_ms: 900, patched: false }];
    assert.deepEqual(saveRequest(open([], { cleanup_segments })).cleanupSegments, cleanup_segments);
  });

  test('what changed while saving is still unsaved', () => {
    const sent = moveNotes(select(solo, 0), { beats: 1 });
    assert.equal(unsaved(markSaved(sent, sent)).chart, false);
    assert.equal(unsaved(markSaved(moveNotes(sent, { beats: 1 }), sent)).chart, true);
    const flagged = setSessionNotes(addFlag(solo, 3), 'x');
    assert.equal(unsaved(markLocalSaved(flagged, flagged)).local, false);
    assert.equal(unsaved(markLocalSaved(addFlag(flagged, 5), flagged)).local, true);
  });
});

describe('as text', () => {
  const song = setEnd(setStart(open([': 0 4 60 Hel', ': 4 4 62 lo_', '- 9', 'F 10 4 64 world_'], {
    headers: ['#LANGUAGE:English', '#MP3:Band - Song.mp3', '#TAGS:Party'],
  }), 0.5), 5000);
  const edit = (from: string | RegExp, to: string, state = song) => applyChartText(state, chartText(state).replace(from, to));

  test('every header, the notes, E', () => {
    assert.equal(chartText(song), [
      '#TITLE:Song', '#ARTIST:Band', '#LANGUAGE:English', '#BPM:300', '#GAP:1000', '#START:0.5', '#END:5000',
      '#MP3:Band - Song.mp3', '#TAGS:Party', ': 0 4 60 Hel', ': 4 4 62 lo ', '- 9', 'F 10 4 64 world ', 'E',
    ].join('\n'));
  });

  test('a duet with the names in both styles and no medley', () => {
    const duet = open(['P1', ': 0 4 60 a', 'P2', ': 2 4 72 b'], {
      headers: ['#P1:Ann', '#DUETSINGERP2:Bo', '#MEDLEYSTARTBEAT:3', '#YEAR:1999'],
    });
    assert.equal(chartText(duet), [
      '#TITLE:Song', '#ARTIST:Band', '#BPM:300', '#GAP:1000', '#P1:Ann', '#P2:Bo', '#DUETSINGERP1:Ann', '#DUETSINGERP2:Bo',
      '#YEAR:1999', 'P1', ': 0 4 60 a', 'P2', ': 2 4 72 b', 'E',
    ].join('\n'));
  });

  test('unchanged: nothing happens', () => {
    assert.equal(applyChartText(song, chartText(song)), song);
  });

  test('changed notes are one undo step, with new ids', () => {
    const state = edit(': 0 4', ': 1 3', select(song, 1));
    assert.deepEqual([show(state)[0], steps(state) - steps(song), selected(state)], [': 1 3 60 Hel', 1, 'none']);
    assert.ok(state.chart.notes.every(n => n.id >= song.nextId));
    assert.deepEqual(undo(state).chart, song.chart);
  });

  test('BPM and GAP as written (0 too); flags and the loop stay at their moments; undo brings both back', () => {
    const state = edit('#BPM:300\n#GAP:1000', '#BPM:600,5\n#GAP:0', setLoop(addFlag(song, 0), 0, 20));
    assert.deepEqual([state.chart.bpm, state.chart.gapMs, show(state)[0]], [600.5, 0, ': 0 4 60 Hel']);
    assert.deepEqual([state.flags[0]?.timeMs, state.flags[0]?.beat, Math.round(state.loop!.startBeat)], [1000, 40, 40]);
    assert.deepEqual([undo(state).chart.bpm, undo(state).chart.gapMs], [300, 1000]);
    const without = edit(/#BPM.*\n#GAP.*\n/, '');
    assert.deepEqual([without.chart.bpm, without.chart.gapMs], [300, 1000]);
  });

  test('a removed #START, #END or #TAGS is gone; a removed #LANGUAGE stays', () => {
    const state = edit(/#(START|END|TAGS|LANGUAGE):.*\n/g, '');
    assert.deepEqual([state.chart.startSec, state.chart.endMs, state.song.tags, state.song.language], [null, null, [], 'English']);
  });

  test('title, artist, language, tags', () => {
    assert.equal(edit('#TITLE:Song', '#TITLE: New ').song.title, 'New');
    assert.deepEqual(edit('Party', 'Draft, Rock').song, { ...song.song, tags: ['Rock'], draft: true });
    assert.equal(setSong(song, { draft: true }).song.draft, true);
  });

  test('refused without notes, title or artist; nothing has changed', () => {
    const none = applyChartText(song, '#TITLE:Song\n#ARTIST:Band\n#BPM:999\nE');
    assert.deepEqual([notice(none), none.chart === song.chart], ['noNotes', true]);
    for (const header of ['TITLE', 'ARTIST']) {
      const state = edit(new RegExp(`#${header}:.*`), `#${header}: `);
      assert.deepEqual([notice(state), state.chart === song.chart], ['songUnnamed', true]);
    }
  });

  test('a solo song becomes a duet, and back', () => {
    const duet = edit(/: 0[^]*E/, 'P1\n: 0 4 60 a\nP2\n: 2 4 72 b\nE');
    assert.deepEqual(show(duet), [': 0 4 60 a /1', ': 2 4 72 b /2']);
    assert.deepEqual(show(edit(/P1\n|P2\n/g, '', duet)), [': 0 4 60 a', ': 2 4 72 b']);
  });
});
