/** The first part is ported from `note_lane_geometry_tests` in `crates/uk-core`. */
import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { stageLayer } from '../src/core.ts';
import { activeLine, averageUsPitch, layOutPage, pitchToRow, roundHalfEven, rowCount, shareAt } from '../src/lane.ts';
import { line, note, phrasesAt } from './helpers.ts';

const shown = (starts: number[], beat: number, extend = 0, leadIn?: number) =>
  activeLine(phrasesAt(...starts), beat, extend, leadIn)?.notes[0]!.startBeat ?? null;

describe('rows', () => {
  test('12 for three and four players', () => assert.deepEqual([1, 2, 3, 4].map(rowCount), [16, 16, 12, 12]));
  test('a higher pitch is higher on the screen', () => assert.ok(pitchToRow(6, 4, 16) < pitchToRow(0, 4, 16)));
  test('octaves wrap into the lane', () => {
    assert.equal(pitchToRow(2, 0, 12), pitchToRow(14, 0, 12));
    for (const rows of [12, 16]) {
      for (let average = -3; average < 3; average += 0.25) {
        for (let pitch = -40; pitch <= 40; pitch++) {
          const row = pitchToRow(pitch, average, rows);
          assert.ok(row >= 0 && row < rows, `pitch ${pitch}, average ${average}: row ${row} of ${rows}`);
        }
      }
    }
  });
  test('the average leaves freestyle out', () => {
    assert.equal(averageUsPitch(line(note(0, 2, 4), note(2, 2, 8), note(4, 2, 90, 'x', 'Freestyle'))), 6);
    assert.equal(averageUsPitch(line(note(0, 2, 90, 'x', 'Freestyle'))), 0);
  });
  test('a half is rounded to the even number', () => assert.deepEqual([2.5, 3.5, -0.5, -1.5, 2.4].map(roundHalfEven).map(v => v + 0), [2, 4, 0, -2, 2]));
});

describe('the phrase to show', () => {
  test('the one being sung, then the next, then the last', () => assert.deepEqual([2, 10, 99].map(b => shown([0, 20], b)), [0, 20, 20]));
  test('it stays for late notes, until the next one starts', () => assert.deepEqual([7.9, 8.1].map(b => shown([0, 8], b, 10)), [0, 8]));
  test('a lead-in hides phrases that are far away', () => {
    assert.equal(shown([0, 100], 30, 0, 20), null);
    assert.equal(shown([0, 100], 85, 0, 20), 100);
    assert.equal(shown([200], 0, 0, 20), null);
    assert.equal(shown([200], 185, 0, 20), 200);
    assert.equal(shown([0, 100], 2, 0, 20), 0);
    assert.equal(shown([0, 100], 150, 0, 20), null);
  });
  test('none without phrases', () => assert.equal(activeLine({ player: 0, lines: [] }, 0), null));
});

test('a phrase fills the width of its lane', () => {
  const page = layOutPage(line(note(10, 2, 0, 'Ka'), note(12, 1, 0, 'ra'), note(16, 4, 0, ' oke ')), 16, 'Normal', text => text.length * 10);
  assert.deepEqual(page.boxes.map(b => [b.x, b.width]), [[0, 0.2], [0.2, 0.1], [0.6, 0.4]]);
  assert.deepEqual(page.boxes.map(b => [b.label, b.labelWidth]), [['Ka', 20], ['', 0], ['oke', 30]], 'no text on one beat');
  assert.equal(shareAt(page, 15), 0.5);
  assert.deepEqual(layOutPage(page.line, 16, 'NoLyrics', () => 0).boxes.map(b => b.label), ['', '', '']);
});

test('the background of every state, as in stage_view_tests', () => {
  assert.equal(stageLayer('Idle', false), 'None');
  assert.equal(stageLayer('Loaded', true), 'None');
  assert.equal(stageLayer('Preview', true), 'BlurredPicture');
  assert.equal(stageLayer('Preview', false), 'BlurredPicture');
  assert.equal(stageLayer('Countdown', true), 'Picture');
  assert.equal(stageLayer('Playing', true), 'Video');
  assert.equal(stageLayer('Paused', true), 'Video');
  assert.equal(stageLayer('Playing', false), 'Backdrop');
  assert.equal(stageLayer('Score', true), 'BlurredPicture');
});
