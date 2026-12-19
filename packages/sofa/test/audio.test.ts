import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { describe, test } from 'node:test';
import { noteText } from '../src/microphone.ts';
import { outputChoices } from '../src/output.ts';

/** Agreed with the core, which has not got it yet. Empty this when it has. */
const AHEAD: readonly string[] = [];

describe('the types are those of crates/uk-app', () => {
  const rust = readFileSync(new URL('../../../crates/uk-app/src/desk/view.rs', import.meta.url), 'utf8');
  const page = readFileSync(new URL('../src/audio-host.ts', import.meta.url), 'utf8');
  const camel = (name: string) => name.replace(/_(\w)/g, (_, letter: string) => letter.toUpperCase());
  const fieldsOf = (text: string, start: RegExp, field: RegExp): string[] => {
    const from = text.search(start);
    assert.ok(from >= 0, String(start));
    const body = text.slice(from, text.indexOf('\n}', from));
    return [...body.matchAll(field)].map(m => camel(m[1]!));
  };
  for (const name of ['PlayerView', 'Mic', 'MicOption', 'CalibrationView', 'ChosenOutput', 'Meter']) {
    test(name, () => {
      const here = fieldsOf(page, new RegExp(`interface ${name} \\{`), /^ {2}readonly (\w+)\??:/gm);
      const there = fieldsOf(rust, new RegExp(`pub struct ${name} \\{`), /^ {4}pub (\w+):/gm);
      const known = (fields: string[]) => fields.filter(field => !AHEAD.includes(field));
      assert.deepEqual(known(here), known(there));
    });
  }
});

describe('microphone and output labels', () => {
  test('notes', () => {
    assert.equal(noteText({ midiNote: 69, frequencyHz: 440 }), 'A4  440 Hz');
    assert.equal(noteText({ midiNote: 60.4, frequencyHz: 267.7 }), 'C4  268 Hz');
    assert.equal(noteText({ midiNote: 11, frequencyHz: null }), 'B-1');
    assert.equal(noteText({ midiNote: null, frequencyHz: null }), '—');
  });

  test('a disconnected output stays available in the list', () => {
    const chosen = { key: 'alsa/jbl|0', name: 'JBL', gain: 1, playingKey: '', note: 'Disconnected' };
    const options = [{ key: chosen.key, label: chosen.name }];
    assert.deepEqual(outputChoices([], chosen), [{ value: chosen.key, label: chosen.name }]);
    assert.deepEqual(outputChoices(options, chosen), [{ value: chosen.key, label: chosen.name }]);
  });
});
