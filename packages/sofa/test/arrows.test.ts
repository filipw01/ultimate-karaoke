import assert from 'node:assert/strict';
import { test } from 'node:test';
import { nearest } from '../src/ui/arrows.ts';

const box = (left: number, top: number, width = 10, height = 10) => ({ left, top, right: left + width, bottom: top + height });

test('the nearest that way; what is straight ahead comes before what is only near', () => {
  const from = box(100, 100);
  const others = [box(130, 100), box(115, 130), box(100, 160), box(60, 100)];
  assert.deepEqual(['ArrowRight', 'ArrowDown', 'ArrowLeft', 'ArrowUp', 'Enter'].map(key => nearest(from, others, key)), [0, 1, 3, -1, -1]);
  assert.equal(nearest(from, [box(200, 115), box(300, 100)], 'ArrowRight'), 0);
  assert.equal(nearest(from, [box(120, 200), box(200, 100)], 'ArrowRight'), 1);
});
