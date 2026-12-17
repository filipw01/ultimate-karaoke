// PARITY.md names a command and tests for everything the model and the view do; they exist.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import * as chart from '@uk/chart';
import * as view from '../../editor-view/src/index.ts';
import * as model from '../src/index.ts';

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');
const inBackticks = (cell: string) => [...cell.matchAll(/`([^`]+)`/g)].map(m => m[1]!);

/** What the gestures ask the app to do. */
const EFFECTS = new Set(['tone', 'toneEnd', 'scrub', 'scrubEnd']);

const rows = read('../PARITY.md').split('\n').filter(line => line.startsWith('| ')).map(line => line.split(' | ').map(cell => cell.trim()))
  .filter(cells => cells[2]?.split(', ').some(kind => kind === 'model' || kind === 'view'));

test('every model and view row of PARITY.md has its command and its tests', () => {
  assert.ok(rows.length > 90);
  for (const [feature = '', , kind = '', command = '', tests = ''] of rows) {
    const commands = inBackticks(command);
    const named = inBackticks(tests);
    for (const [what, source, isOne] of [
      ['model', model, (name: string) => !name.startsWith('view/')], ['view', view, (name: string) => name.startsWith('view/')],
    ] as const) {
      if (!kind.split(', ').includes(what)) continue;
      assert.ok(commands.some(name => name in source), `${feature}: a function of the ${what}`);
      assert.ok(named.some(isOne), `${feature}: a test of the ${what}`);
    }
    for (const name of commands) {
      assert.ok(name in model || name in view || name in chart || EFFECTS.has(name), `${feature}: ${name}`);
    }
    for (const name of named) {
      const [, inView, file, title] = /^(view\/)?(\w+): (.+)$/.exec(name) ?? [];
      const code = read(`${inView ? '../../editor-view/test' : '.'}/${file}.test.ts`).replaceAll('\\\'', '\'');
      assert.ok(code.includes(`('${title}'`) || code.includes(`(\`${title}`), `${feature}: ${name}`);
    }
  }
});

test('every row says what the whole editor has; what is ticked names tests that exist', () => {
  const all = read('../PARITY.md').split('\n').filter(line => line.startsWith('| ')).map(line => line.slice(1, -1).split('|').map(cell => cell.trim()))
    .filter(cells => cells.length > 4 && cells[0] !== 'Feature');
  assert.ok(all.length > 100);
  for (const cells of all) {
    assert.equal(cells.length, 6, cells[0]);
    const [feature = '', , kind = '', , , state = ''] = cells;
    assert.match(state, /^(✔|open: 4[dfg]|uk-audio|—)/, feature);
    const named = inBackticks(state);
    if (state.startsWith('✔') && !/model|view/.test(kind)) assert.ok(named.length || state.includes('demo'), `${feature}: a test of the editor`);
    for (const name of named) {
      const [, file, title = ''] = /^editor\/(\w+): (.+)$/.exec(name) ?? [];
      assert.ok(read(`../../editor/test/${file}.test.ts`).replaceAll('\\\'', '\'').includes(`${title}'`), `${feature}: ${name}`);
    }
  }
});

test('nothing of the overview is missing', () => {
  const overview = read('../../../creator/docs/features/overview.md').split(/^## /m);
  const items = ['Piano Roll Editor', 'Playback & Audio', 'Loop & Navigation'].flatMap(title =>
    [...overview.find(section => section.startsWith(title))!.matchAll(/^- \*\*(.+?)\*\*/gm)].map(m => m[1]!));
  assert.ok(items.length > 30);
  const parity = read('../PARITY.md');
  assert.deepEqual(items.filter(item => !parity.includes(`| ${item} |`)), []);
});

test('every command is in PARITY.md', () => {
  const named = new Set(rows.flatMap(cells => inBackticks(cells[3]!)));
  const commands = ['edit', 'select', 'clipboard', 'duet', 'timing', 'history', 'markers', 'cleanup'].flatMap(file =>
    [...read(`../src/${file}.ts`).matchAll(/^export (?:function|const) ([a-z]\w*)\((?:\s*)state: EditorState/gm)].map(m => m[1]!));
  assert.ok(commands.length > 40);
  assert.deepEqual(commands.filter(name => !named.has(name)), []);
});

test('every gesture is in PARITY.md', () => {
  const named = new Set(rows.flatMap(cells => inBackticks(cells[3]!)));
  const all = [...read('../../editor-view/src/gestures.ts').matchAll(/^export function ([a-z]\w*)\((?:\s*)stage: Stage/gm)].map(m => m[1]!);
  assert.deepEqual(all.filter(name => !named.has(name)), []);
});
