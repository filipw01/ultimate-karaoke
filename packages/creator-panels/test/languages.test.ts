import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { describe, test } from 'node:test';

const folder = new URL('../languages/', import.meta.url);
const read = (name: string): Record<string, string> => JSON.parse(readFileSync(new URL(name, folder), 'utf8'));
const ofApp = (name: string): Record<string, string> => JSON.parse(readFileSync(new URL(`../../../languages/${name}`, import.meta.url), 'utf8'));
const en = read('en.json');
const files = readdirSync(folder);

const LANGUAGES = ['en.json', 'pl.json'];

describe('texts', () => {
  test('English and Polish', () => assert.deepEqual(files.sort(), LANGUAGES));

  for (const name of files) {
    test(name, () => {
      const texts = read(name);
      assert.deepEqual(Object.keys(texts), Object.keys(en), 'the same keys in the same order');
      const places = (text: string) => [...text.matchAll(/\{\d\}/g)].map(m => m[0]).sort().join();
      assert.deepEqual(Object.keys(en).filter(key => places(texts[key]!) !== places(en[key]!)), [], 'the same places for values');
      assert.deepEqual(Object.keys(en).filter(key => !texts[key]?.trim()), []);
      assert.deepEqual(Object.keys(en).filter(key => ofApp(name)[key] !== undefined), [], 'the app has none of them');
    });
  }

  test('each is used, and has this package\'s prefix', () => {
    const sources = readdirSync(new URL('../src/', import.meta.url), { recursive: true, encoding: 'utf8' }).filter(name => /\.tsx?$/.test(name))
      .map(name => readFileSync(new URL(`../src/${name}`, import.meta.url), 'utf8')).join('\n');
    assert.deepEqual(Object.keys(en).filter(key => !sources.includes(`'${key}'`) || !key.startsWith('create.')), []);
  });
});
