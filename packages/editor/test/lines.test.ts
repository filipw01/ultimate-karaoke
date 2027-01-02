/** The list of lines under the preview: what stands in it, and which line is marked. */
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { setText } from '@uk/editor-model';
import { linesAt, songLines, sungOf } from '../src/lines.ts';
import { LINES, chart, open, pointAt } from './helpers.ts';

const shown = (lines: ReturnType<typeof songLines>) => lines.map(({ singer, startMs, endMs, text }) => `${singer} ${startMs}-${endMs} ${text}`);

test('each line with its text, from its first note to the end of its last', async () => {
  const { session } = await open(chart(...LINES));
  assert.deepEqual(shown(songLines(session.state.editor)), ['null 1000-1400 Hello', 'null 1600-2400 world again']);
});

test('the line that is sung, in a pause the one before it, and none before the first', async () => {
  const { session } = await open(chart(...LINES));
  const lines = songLines(session.state.editor);
  const at = [0, 900, 996, 1399, 1500, 1600, 9000].map(ms => linesAt(lines, ms).join());
  assert.deepEqual(at, ['', '', '0', '0', '0', '1', '1']);
  assert.deepEqual([900, 1000, 1200].map(ms => lines[0]!.text.slice(0, sungOf(lines[0]!, ms))), ['', 'Hel', 'Hello']);
});

test('a duet: whose line it is; what both sing alike is there once; two can be sung at a time', async () => {
  const { session } = await open(chart('P1', ': 0 4 60 both', '- 8', ': 10 10 60 mine', 'P2', ': 0 4 60 both', '- 8', ': 12 4 64 yours'));
  const lines = songLines(session.state.editor);
  assert.deepEqual(shown(lines), ['both 1000-1200 both', '1 1500-2000 mine', '2 1600-1800 yours']);
  assert.deepEqual([1100, 1550, 1700, 1900].map(ms => linesAt(lines, ms).join()), ['0', '1', '1,2', '1']);
});

test('it follows edits at once: the text, and a line that begins elsewhere', async () => {
  const { session } = await open(chart(...LINES));
  session.pointer.down(pointAt(session, 1, 60));
  session.pointer.up(pointAt(session, 1, 60));
  session.change(editor => setText(editor, 'Yel'));
  assert.equal(songLines(session.state.editor)[0]!.text, 'Yello');
  session.run({ do: 'move', beats: 2 });
  assert.equal(songLines(session.state.editor)[0]!.startMs, 1100);
});
