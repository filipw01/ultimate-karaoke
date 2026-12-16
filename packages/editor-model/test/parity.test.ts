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
