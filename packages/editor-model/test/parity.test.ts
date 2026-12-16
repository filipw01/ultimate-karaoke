// PARITY.md names a command and tests for everything the model does; they exist.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import * as model from '../src/index.ts';

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');
const inBackticks = (cell: string) => [...cell.matchAll(/`([^`]+)`/g)].map(m => m[1]!);

const rows = read('../PARITY.md').split('\n').filter(line => line.startsWith('| ')).map(line => line.split(' | ').map(cell => cell.trim()))
  .filter(cells => cells[2]?.split(', ').includes('model'));

test('every model row of PARITY.md has its command and its tests', () => {
  assert.ok(rows.length > 50);
  for (const [feature = '', , , command = '', tests = ''] of rows) {
    const commands = inBackticks(command);
    const named = inBackticks(tests);
    assert.ok(commands.length && named.length, feature);
    for (const name of commands) assert.ok(name in model, `${feature}: ${name}`);
    for (const name of named) {
      const [, file, title] = /^(\w+): (.+)$/.exec(name) ?? [];
      const code = read(`./${file}.test.ts`).replaceAll('\\\'', '\'');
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
