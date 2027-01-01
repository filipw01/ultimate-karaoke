// The small parts without a page: menus, notices, tools, the sound's plan, languages, what is kept of the view.
import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import type { ChartProblem } from '@uk/chart';
import { openChart, selectIds, setLoop, setStart, toggleLoop, setRecorded } from '@uk/editor-model';
import type { EditorState, Notice } from '@uk/editor-model';
import { languageChoices, languageCodes, languageHeader } from '../src/languages.ts';
import { NOTE_TYPES, menuFor, menuOfSelected, setType } from '../src/menus.ts';
import type { Menu, MenuEntry } from '../src/menus.ts';
import { noticeText } from '../src/notices.ts';
import { makePlan } from '../src/plan.ts';
import { say } from '../src/texts.ts';
import { TOOL_GROUPS, isToolShown } from '../src/tools.ts';
import { FIRST_VIEW, chooseSource, readView } from '../src/view-settings.ts';
import { LINES, chart, t } from './helpers.ts';

const opened = (lines: string[] = LINES, cleanup: [number, number][] = []): EditorState => openChart({
  ultrastar_content: chart(...lines), bpm: 300, gap_ms: 1000, audio_duration: 10,
  cleanup_segments: cleanup.map(([start_ms, end_ms]) => ({ start_ms, end_ms })),
});
const select = (editor: EditorState, ...texts: string[]): EditorState => ({
  ...editor, selection: selectIds(editor.chart.notes.filter(n => 'syllable' in n && texts.includes(n.syllable.trim())).map(n => n.id)),
});
const idOf = (editor: EditorState, text: string) => editor.chart.notes.find(n => 'syllable' in n && n.syllable.trim() === text)!.id;
const context = { playheadBeat: 0, step: 1 };
const entriesOf = (menu: Menu | null): MenuEntry[] => menu!.parts.flatMap(part => (part.kind === 'entries' ? part.entries : []));
const told = (menu: Menu | null) => entriesOf(menu).map(entry => say(t, entry.text));
const doing = (editor: EditorState, menu: Menu | null, text: string): EditorState => {
  const { action } = entriesOf(menu).find(entry => say(t, entry.text) === text)!;
  assert.ok('edit' in action);
  return action.edit(editor);
};
const DUET = ['P1', ': 0 4 60 a', ': 10 4 60 b', '- 15', ': 20 4 60 c', 'P2', ': 0 4 60 a', ': 30 4 64 d'];

describe('menus', () => {
  test('of one note', () => {
    const editor = select(opened(), 'world');
    const menu = menuFor(editor, { on: 'note', id: idOf(editor, 'world'), beat: 13 }, context);
    assert.deepEqual(menu?.parts.map(p => p.kind), ['text', 'entries', 'types', 'entries', 'entries']);
    assert.deepEqual(told(menu), ['Play its pitch', 'Split', 'Join with the previous', 'Join with the next', 'Split by vibrato…', 'Cut', 'Copy', 'Delete']);
    assert.deepEqual(menu?.parts.flatMap(p => (p.kind === 'entries' ? p.entries : [])).find(e => 'vibrato' in e.action)?.action, { vibrato: idOf(editor, 'world') });
    // Split where it was clicked, or at the playhead if that is inside
    const beats = (playheadBeat: number) =>
      doing(editor, menuFor(editor, { on: 'note', id: 0, beat: 13 }, { ...context, playheadBeat }), 'Split').chart.notes.map(n => n.startBeat);
    assert.deepEqual([beats(0)[4], beats(14)[4]], [13, 14]);
  });

  test('of several notes', () => {
    const editor = select(opened(), 'world', 'a');
    const menu = menuFor(editor, { on: 'note', id: 0, beat: 13 }, context)!;
    assert.deepEqual([say(t, menu.title!), told(menu)], ['Selected notes: 2', ['Cut', 'Copy', 'Delete']]);
    const types = menu.parts.find(p => p.kind === 'types');
    assert.equal(types?.kind === 'types' && types.type, null);
    const action = setType('rap');
    assert.ok('edit' in action);
    assert.equal(action.edit(editor).chart.notes.filter(n => 'isRap' in n && n.isRap).length, 2);
    assert.equal(NOTE_TYPES.length, 5);
  });

  test('singers in a duet', () => {
    const editor = opened(DUET);
    const own = menuFor(select(editor, 'b'), { on: 'note', id: 0, beat: 11 }, context);
    assert.deepEqual(told(own).slice(5, 8), ['Give to Singer 2', 'Also for Singer 2', 'Select all notes of Singer 1']);
    const linked = menuFor(select(editor, 'a'), { on: 'note', id: 0, beat: 1 }, context);
    assert.deepEqual(told(linked).slice(5, 9), ['Separate', 'Only Singer 1', 'Only Singer 2', 'Select all notes of Singer 1']);
    const mixed = menuFor(select(editor, 'a', 'b'), { on: 'note', id: 0, beat: 1 }, context)!;
    assert.ok(mixed.parts.some(p => p.kind === 'hint'));
  });

  test('of a line break, a flag, an empty place, what was copied', () => {
    const duet = opened(DUET);
    const line = duet.chart.notes.find(n => !('syllable' in n))!;
    const breakMenu = menuFor({ ...duet, selection: selectIds([line.id]) }, { on: 'break', id: line.id, beat: 15 }, context);
    assert.deepEqual([say(t, breakMenu!.title!), told(breakMenu)], ['Line break at beat 15: Only Singer 1', ['Both singers', 'Only Singer 2', 'Move left', 'Move right', 'Delete']]);

    const empty = menuFor(opened(), { on: 'empty', beat: 40, pitch: 60, traced: null }, context);
    assert.deepEqual([say(t, empty!.title!), told(empty)], ['Beat 40, C4', ['Add a note', 'Add a line break', 'Add a flag', 'Playhead here']]);
    const flagged = doing(opened(), empty, 'Add a flag');
    assert.equal(flagged.flags.length, 1);
    const flag = menuFor(flagged, { on: 'flag', id: flagged.flags[0]!.id, beat: 40 }, context);
    assert.equal(doing(flagged, flag, 'Delete').flags.length, 0);
    assert.equal(menuFor(flagged, { on: 'flag', id: 999, beat: 40 }, context), null);
    const traced = menuFor(opened(), { on: 'empty', beat: 40, pitch: 60, traced: { beat: 39, pitch: 62, duration: 6 } }, context);
    assert.equal(doing(opened(), traced, 'Add a note as sung (D4)').chart.notes.at(-1)?.startBeat, 39);
    assert.equal(menuFor(opened(), { on: 'paste', beat: 40 }, context), null);
  });

  test('of the waveform and its silenced parts', () => {
    const editor = opened(LINES, [[1000, 2000], [2100, 3000]]);
    const [first, second] = editor.chart.cleanup;
    const between = menuFor(editor, { on: 'waveform', ms: 2050 }, context);
    assert.deepEqual(told(between), ['Silence a part here', 'Join the silenced parts on both sides', 'Playhead here']);
    assert.equal(doing(editor, between, 'Join the silenced parts on both sides').chart.cleanup.length, 1);
    const left = menuFor(editor, { on: 'cleanup', id: first!.id, ms: 1500 }, context);
    const right = menuFor(editor, { on: 'cleanup', id: second!.id, ms: 2500 }, context);
    assert.deepEqual([told(left), told(right)], [
      ['Split here', 'Join with the next one', 'Sing it again…', 'Make its words and notes again…', 'Delete'],
      ['Split here', 'Join with the previous one', 'Sing it again…', 'Make its words and notes again…', 'Delete'],
    ]);
    assert.equal(doing(editor, right, 'Join with the previous one').chart.cleanup.length, 1);
    assert.equal(doing(editor, left, 'Split here').chart.cleanup.length, 3);
  });

  test('in the loop: its words and notes again; a recording can be emptied', () => {
    const looped = setLoop(opened(), 0, 40);
    for (const target of [{ on: 'waveform', ms: 2000 }, { on: 'empty', beat: 20, pitch: 60, traced: null }] as const) {
      const entry = menuFor(looped, target, context)!.parts.flatMap(p => (p.kind === 'entries' ? p.entries : [])).find(e => 'regenerate' in e.action);
      assert.deepEqual(entry?.action, { regenerate: { startMs: 1000, endMs: 3000, of: 'loop' } });
    }
    assert.equal(told(menuFor(looped, { on: 'waveform', ms: 5000 }, context)).length, 2);
    const recorded = setRecorded(opened(LINES, [[1000, 2000]]), opened(LINES, [[1000, 2000]]).chart.cleanup[0]!.id, true);
    const menu = menuFor(recorded, { on: 'cleanup', id: recorded.chart.cleanup[0]!.id, ms: 1500 }, context);
    assert.ok(told(menu).includes('Sing it once more…'));
    assert.equal(doing(recorded, menu, 'Delete the recording, keep it silent').chart.cleanup[0]!.recorded, false);
  });

  test('the one that E opens', () => {
    assert.equal(menuOfSelected(opened()), null);
    assert.deepEqual(menuOfSelected(select(opened(), 'a', 'world')), { on: 'note', id: idOf(opened(), 'world'), beat: 14, pitch: 64 });
  });
});

test('every notice is a text', () => {
  const names = { p1: 'Ann', p2: 'Bob' };
  const problem: ChartProblem = { kind: 'overlap', beat: 0, ids: [1, 2] };
  const notices: Notice[] = [
    { code: 'singerBusy', singer: 2 }, { code: 'breakForOneSinger', singer: 1 }, { code: 'bpmTooLow', bpm: 40 }, { code: 'spacesFixed', count: 0 },
    { code: 'spacesFixed', count: 3 }, { code: 'problem', problem, index: 2, total: 5, singer: 2 },
  ];
  assert.deepEqual(notices.map(notice => say(t, noticeText(notice, names))), [
    'Bob already sings there', 'Added for Ann only: Bob sings there', '40 BPM is too low', 'No spaces to fix', 'Fixed spaces: 3',
    '2/5: Notes overlap (Bob)',
  ]);
});

describe('the toolbar', () => {
  const use = {
    editor: opened(), metronome: false, speed: 1, singing: false, hasSung: false, tracing: false, traceShown: false, pitchLine: false,
  };
  const hidden = new Set(TOOL_GROUPS.flatMap(group => group.tools.map(tool => tool.id)));
  test('a hidden tool shows while it is in use', () => {
    assert.equal(isToolShown('loop', new Set(), use), true);
    assert.equal(isToolShown('loop', hidden, use), false);
    assert.equal(isToolShown('loop', hidden, { ...use, editor: toggleLoop(opened(), 0, { from: 0, to: 40 }) }), true);
    assert.equal(isToolShown('metronome', hidden, { ...use, metronome: true }), true);
    assert.equal(isToolShown('speed', hidden, { ...use, speed: 0.5 }), true);
    assert.deepEqual((['mic', 'vocal', 'pitch'] as const).map(id => isToolShown(id, hidden, use)), [false, false, false]);
    assert.equal(isToolShown('mic', hidden, { ...use, hasSung: true }), true);
    assert.equal(isToolShown('vocal', hidden, { ...use, traceShown: true }), true);
    assert.equal(isToolShown('pitch', hidden, { ...use, pitchLine: true }), true);
    assert.equal(isToolShown('duet', hidden, { ...use, editor: opened(DUET) }), true);
    assert.equal(isToolShown('txt', hidden, { ...use, editor: setStart(opened(), 0.5) }), false);
  });
});

test('the sound\'s plan: tones where the notes are, clicks on the grid', () => {
  const plan = makePlan(opened(), { tones: true, onlyActive: false, metronome: true });
  assert.deepEqual(plan.tones[0], { startMs: 1000, endMs: 1200, pitch: 60 });
  assert.equal(plan.tones.length, 5);
  assert.ok(plan.clicks.some(click => click.accent && click.atMs === 1000));
  assert.ok(plan.clicks.every(click => click.atMs >= 0 && click.atMs <= 10_000));
  const duet = opened(DUET);
  const tones = (onlyActive: boolean) => makePlan(duet, { tones: true, onlyActive, metronome: false }).tones.length;
  assert.deepEqual([tones(true), tones(false)], [3, 4]);
  assert.deepEqual(makePlan(setLoop(duet, 0, 20), { tones: false, onlyActive: false, metronome: false }), { tones: [], clicks: [] });
});

test('languages of the header as codes', () => {
  assert.deepEqual(['pl', 'en-GB'].map(locale => languageChoices(locale).slice(0, 3).map(({ code }) => code)), [['pl', 'en', 'af'], ['en', 'af', 'sq']]);
  assert.deepEqual([languageCodes('German'), languageCodes('English, Italian'), languageCodes('Klingonese')], [['de'], ['en', 'it'], []]);
  assert.deepEqual(['de', 'ht'].map(languageHeader), ['German', 'Haitian Creole']);
});

test('what is kept of the view: only what makes sense', () => {
  assert.deepEqual(readView(null), FIRST_VIEW);
  for (const broken of ['{', '3', 'null', '[]', '"x"']) assert.deepEqual(readView(broken), FIRST_VIEW);
  const view = readView('{"zoom":30,"speed":0.3,"follow":"steady","volume":2,"waveform":0,"x":1}');
  assert.deepEqual(view, { ...FIRST_VIEW, zoom: 30, follow: 'steady', waveform: 0 });
  const has = (...sources: ('vocals' | 'edited' | 'original')[]) => new Set(sources);
  assert.deepEqual([
    chooseSource(null, has('vocals', 'edited', 'original')), chooseSource(null, has('original')), chooseSource('edited', has('vocals', 'original')),
    chooseSource('original', has('vocals', 'original')),
  ], ['edited', 'original', 'original', 'original']);
});
