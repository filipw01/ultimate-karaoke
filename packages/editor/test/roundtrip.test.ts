// The shared charts through the editor with a fake engine: opened and saved without an edit nothing is different.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { describe, test } from 'node:test';
import { open, settle } from './helpers.ts';
import type { Opened } from './helpers.ts';

const folder = new URL('../../../fixtures/charts/', import.meta.url);
const names = readdirSync(folder).filter(name => name.endsWith('.txt'));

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

/** Everything in the chart and the song but the ids, and the ends of line breaks, which no chart needs. */
function content({ session }: Opened): unknown {
  const { chart, song } = session.state.editor;
  const notes = chart.notes.map(({ id: _, ...note }) => (note.type === 'break' ? { type: note.type, startBeat: note.startBeat, singer: note.singer } : note));
  return { ...chart, notes, cleanup: chart.cleanup.map(({ id: _, ...range }) => range), song };
}

describe('opened and saved', () => {
  test('there are charts', () => assert.ok(names.length >= 38));
  for (const name of names) {
    test(name, async () => {
      const o = await open(decode(readFileSync(new URL(name, folder))));
      const before = content(o);
      await o.session.close();
      assert.equal(o.engine.calls.includes('save'), false, 'nothing to save');

      const again = await open(decode(readFileSync(new URL(name, folder))));
      await again.session.save({ force: true });
      await settle();
      const { text } = again.engine.songs['song']!;
      assert.equal(again.engine.calls.at(-1), 'save');
      const reopened = await open(text);
      assert.deepEqual(content(reopened), before);

      // Saved once more, the file stays as it is
      await reopened.session.save({ force: true });
      assert.equal(reopened.engine.songs['song']!.text, text);
    });
  }
});
