// The shared charts of fixtures/charts, read by the Rust and Python parsers too (see the README there).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import {
  chartHeaders, isBreak, isDuet, notesToUltrastar, parseUltrastar, singerNames, songStatus, track,
} from '../src/index.ts';
import type { ChartElement, ChartHeaders, Singer, SingerNames, SungBy } from '../src/index.ts';

type Kind = 'normal' | 'golden' | 'rap' | 'rapGolden' | 'freestyle';
type Element =
  | { type: Kind; startBeat: number; duration: number; pitch: number; syllable: string; singer?: SungBy }
  | { type: 'break'; startBeat: number; endBeat?: number; singer?: SungBy };

interface Expected {
  about: string;
  headers: ChartHeaders;
  read: { tags?: string[]; draft?: boolean; singers?: SingerNames };
  tracks: { singer: Singer | null; elements: Element[] }[];
  merged?: Element[];
  differs?: { typescript?: Partial<Pick<Expected, 'tracks'>> };
}

const folder = new URL('../../../fixtures/charts/', import.meta.url);
const names = readdirSync(folder).filter(name => name.endsWith('.txt')).map(name => name.slice(0, -'.txt'.length));

/** The package gets text: the app's core or the engine decodes the file. This does it for the test. */
function decode(bytes: Uint8Array): string {
  const [first, second] = bytes;
  if (first === 0xff && second === 0xfe) return new TextDecoder('utf-16le').decode(bytes);
  if (first === 0xfe && second === 0xff) return new TextDecoder('utf-16be').decode(bytes);
  if (second === 0) return new TextDecoder('utf-16le').decode(bytes);
  try {
    return new TextDecoder('utf-8', { fatal: true }).decode(bytes);
  } catch {
    return new TextDecoder('windows-1252').decode(bytes);
  }
}

/** An element of the package in the fixtures' form. */
function plain(el: ChartElement, withSinger = false): Element {
  const singer = withSinger && el.singer !== undefined ? { singer: el.singer } : {};
  if (isBreak(el)) return { type: 'break', startBeat: el.startBeat, ...(el.endBeat != null ? { endBeat: el.endBeat } : {}), ...singer };
  const type: Kind = el.isFreestyle ? 'freestyle' : el.isRap ? (el.isGolden ? 'rapGolden' : 'rap') : el.isGolden ? 'golden' : 'normal';
  return { type, startBeat: el.startBeat, duration: el.duration, pitch: el.pitch, syllable: el.syllable, ...singer };
}

test('there are charts, each with its expected result', () => {
  assert.ok(names.length > 30);
});

for (const name of names) {
  const expected = JSON.parse(readFileSync(new URL(`${name}.expected.json`, folder), 'utf8')) as Expected;
  const tracks = expected.differs?.typescript?.tracks ?? expected.tracks;
  const duet = tracks.some(t => t.singer !== null);

  test(`${name}: ${expected.about}`, () => {
    const content = decode(readFileSync(new URL(`${name}.txt`, folder)));
    const parsed = parseUltrastar(content);

    assert.deepEqual(chartHeaders(content), expected.headers);
    assert.deepEqual(songStatus(chartHeaders(content)['TAGS']),
      { tags: expected.read.tags ?? [], draft: expected.read.draft ?? false });

    assert.equal(isDuet(content), duet);
    if (duet) {
      assert.deepEqual(singerNames(chartHeaders(content)), expected.read.singers ?? { p1: 'Singer 1', p2: 'Singer 2' });
      assert.deepEqual(parsed.map(el => plain(el, true)), expected.merged);
    }
    for (const { singer, elements } of tracks) {
      assert.deepEqual((singer ? track(parsed, singer) : parsed).map(el => plain(el)), elements);
    }

    // Written and read again, nothing changes but the second number of a line break, which isn't written
    const withoutEnd = (els: ChartElement[]) => els.map(el => (isBreak(el) ? { ...plain(el, true), endBeat: undefined } : plain(el, true)));
    assert.deepEqual(withoutEnd(parseUltrastar(notesToUltrastar(parsed))), withoutEnd(parsed));
  });
}
