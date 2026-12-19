// A chart opened and saved, or opened as text and applied, is the same chart: for the shared charts of fixtures/charts and,
// with UK_SONGS=<folder>, for every chart in a folder of songs (only read).
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { isBreak, notesToUltrastar, tagsHeader } from '@uk/chart';
import { applyChartText, chartText, gridOf, namesOf, openChart, renameSingers, saveRequest, undo } from '../src/index.ts';
import type { EditorState } from '../src/index.ts';
import { freeze } from './helpers.ts';

/** As the app's core decodes a file. */
function decode(bytes: Uint8Array): string {
  const [first, second] = bytes;
  if (first === 0xfe && second === 0xff) return new TextDecoder('utf-16be').decode(bytes);
  if ((first === 0xff && second === 0xfe) || second === 0) return new TextDecoder('utf-16le').decode(bytes);
  try {
    return new TextDecoder('utf-8', { fatal: true }).decode(bytes);
  } catch {
    return new TextDecoder('windows-1252').decode(bytes);
  }
}

function load(text: string): EditorState {
  const value = (key: string) => parseFloat(new RegExp(`^#${key}:(.*)`, 'mi').exec(text)?.[1]?.replace(',', '.') ?? '');
  return freeze(openChart({
    ultrastar_content: text, bpm: value('BPM') || 300, gap_ms: Math.trunc(value('GAP')) || 0, audio_duration: 240,
  }));
}

/** Everything but the ids, and the ends of line breaks, which no chart needs. */
function content(state: EditorState): unknown {
  const { chart, song } = state;
  return {
    notes: chart.notes.map(({ id: _, ...n }) => (isBreak(n) ? { type: n.type, startBeat: n.startBeat, singer: n.singer } : n)),
    grid: gridOf(chart), headers: chart.headers, downbeat: chart.downbeatOffsetMs, metronome: chart.metronome, song, startSec: chart.startSec, endMs: chart.endMs,
  };
}

/** The file the engine makes of a save. */
function savedText(state: EditorState): string {
  const { notes, bpm, gapMs, extraHeaders } = saveRequest(state);
  const { title, artist, language, tags, draft } = state.song;
  return [
    `#TITLE:${title}`, `#ARTIST:${artist}`, `#LANGUAGE:${language}`, `#BPM:${bpm}`, `#GAP:${gapMs}`,
    ...extraHeaders.map(h => `#${h.key}:${h.value}`), `#TAGS:${tagsHeader(tags, draft)}`, notesToUltrastar(notes), 'E',
  ].join('\n');
}

const duetHeaders = /^(P[123]|DUETSINGERP[123]|MEDLEY(START|END)BEAT)$/i;

function check(text: string): void {
  const state = load(text);
  assert.deepEqual(content(load(savedText(state))), content(state), 'saved');

  const shown = chartText(state);
  assert.equal(applyChartText(state, shown), state, 'the text unchanged');
  if (!state.chart.notes.length || !state.song.title || !state.song.artist) return;
  const applied = applyChartText(state, `${shown}\n`);
  // As text, a duet's names are written in both styles
  const named = ({ chart, ...rest }: EditorState): EditorState =>
    ({ ...rest, chart: { ...chart, headers: chart.headers.filter(h => !duetHeaders.test(h.key) || !chart.notes.some(n => n.singer)) } });
  assert.deepEqual(content(named(applied)), content(named(state)), 'applied as text');
  assert.equal(chartText(applied), shown, 'shown again');
  assert.deepEqual(undo(applied).chart, state.chart);
}

describe('the shared charts', () => {
  const folder = fileURLToPath(new URL('../../../fixtures/charts/', import.meta.url));
  const names = readdirSync(folder).filter(name => name.endsWith('.txt'));
  test('there are some', () => assert.ok(names.length >= 38));
  for (const name of names) test(name, () => check(decode(readFileSync(join(folder, name)))));
});

const songs = process.env['UK_SONGS'];
test('a folder of songs', { skip: songs ? false : 'set UK_SONGS to a folder' }, () => {
  const charts = readdirSync(songs!, { recursive: true, encoding: 'utf8' }).filter(name => name.toLowerCase().endsWith('.txt'))
    .map(name => ({ name, text: decode(readFileSync(join(songs!, name))) }))
    .filter(({ text }) => /^﻿?#\w+:/.test(text));
  assert.ok(charts.length);
  const different = charts.flatMap(({ name, text }) => {
    try {
      check(text);
      return [];
    } catch (error) {
      return [`${name}: ${String(error).slice(0, 600)}`];
    }
  });
  console.log(`${charts.length} charts`);
  assert.deepEqual(different, []);
});

test('renamed duet descriptions replace legacy headers and survive a save and reopen', () => {
  const song = load('#TITLE:Pair\n#ARTIST:Demo\n#BPM:300\n#DUETSINGERP1:Anna\n#DUETSINGERP2:Ben\nP1\n: 0 4 0 La\nP2\n: 6 4 2 La\nE');
  assert.deepEqual(namesOf(song), { p1: 'Anna', p2: 'Ben' });
  const changed = { p1: 'Freddie Mercury', p2: 'David Bowie, the lower voice' };
  const saved = savedText(renameSingers(song, changed));
  assert.match(saved, /^#P1:Freddie Mercury$/m);
  assert.match(saved, /^#P2:David Bowie, the lower voice$/m);
  assert.doesNotMatch(saved, /#DUETSINGER/);
  assert.deepEqual(namesOf(load(saved)), changed);
});
