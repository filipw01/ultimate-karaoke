import assert from 'node:assert/strict';
import { test } from 'node:test';
import { youTubeId } from '../src/youtube.ts';

test('the id of a YouTube address, as crates/uk-core finds it', () => {
  const id = 'dQw4w9WgXc-';
  for (const address of [
    `https://www.youtube.com/watch?v=${id}`, `https://www.youtube.com/watch?list=x&v=${id}&t=3`, `https://youtu.be/${id}?si=1`, `https://youtube.com/shorts/${id}`,
    `https://www.youtube.com/embed/${id}`, ` ${id} `,
  ]) assert.equal(youTubeId(address), id, address);
  for (const address of ['', 'a song', 'https://www.youtube.com/watch?v=short', 'https://example.com/a-video']) assert.equal(youTubeId(address), null, address);
});
