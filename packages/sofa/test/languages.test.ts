import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { describe, test } from 'node:test';

const folder = new URL('../languages/', import.meta.url);
const ofApp = new URL('../../../languages/', import.meta.url);
const read = (name: string, from = folder): Record<string, string> => JSON.parse(readFileSync(new URL(name, from), 'utf8'));
const en = read('en.json');
const files = ['en.json', 'pl.json'];

describe('texts', () => {
  test('English and Polish', () => assert.deepEqual(readdirSync(folder).sort(), files));

  for (const name of files) {
    test(name, () => {
      const texts = read(name);
      assert.deepEqual(Object.keys(texts), Object.keys(en), 'the same keys in the same order');
      const places = (text: string) => [...text.matchAll(/\{\d[^}]*\}/g)].map(m => m[0]).sort().join();
      assert.deepEqual(Object.keys(en).filter(key => places(texts[key]!) !== places(en[key]!)), [], 'the same places for values');
      const app = read(name, ofApp);
      assert.deepEqual(Object.keys(en).filter(key => app[key] !== undefined && app[key] !== texts[key]), [], 'where the app has the key, the same text');
    });
  }

  test('settings and sessions use the current screen names', () => {
    for (const name of files) {
      const obsolete = /game player|songbook|audio input|odtwarzacz(?:u|a)? gry|śpiewnik|wejście audio/i;
      assert.deepEqual(Object.entries(read(name)).filter(([, text]) => obsolete.test(text)), []);
    }
  });

  test('each is used outside the deferred controls', () => {
    const sources = readdirSync(new URL('../src/', import.meta.url), { recursive: true, encoding: 'utf8' }).filter(name => name !== 'ui/later.tsx' && /\.tsx?$/.test(name))
      .map(name => readFileSync(new URL(`../src/${name}`, import.meta.url), 'utf8')).join('\n');
    assert.deepEqual(Object.keys(en).filter(key => !sources.includes(`'${key}'`)), []);
  });
});
