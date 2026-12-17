import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { describe, test } from 'node:test';
import { SINGLE_SCREEN_MODES } from '../src/displays-host.ts';
import { numberOf, stateOf, useOf, waitsForSongEnd } from '../src/displays.ts';
import { FakeDisplays } from '../demo/fakes.ts';

const variants = (file: string, name: string): string[] => {
  const rust = readFileSync(new URL(`../../../crates/uk-core/src/displays/${file}`, import.meta.url), 'utf8');
  const body = rust.slice(rust.indexOf(`pub enum ${name} {`));
  return [...body.slice(0, body.indexOf('\n}')).matchAll(/^ {4}(\w+)(?: = \d+)?,/gm)].map(m => m[1]!);
};

describe('displays', () => {
  test('have the core\'s names', () => {
    assert.deepEqual(variants('single_screen.rs', 'SingleScreenMode'), SINGLE_SCREEN_MODES);
    assert.deepEqual(variants('display_config.rs', 'DisplayId'), new FakeDisplays().view.displays.map(display => display.id));
  });

  test('closed, open, fullscreen', () => {
    const [first, second] = new FakeDisplays().view.displays;
    assert.deepEqual([numberOf(first!), numberOf(second!)], [1, 2]);
    assert.equal(stateOf(first!), 'state.closed');
    assert.equal(stateOf({ ...first!, isOpen: true }), 'state.open');
    assert.equal(stateOf({ ...first!, isOpen: true, isFullscreen: true }), 'state.fullscreen');
  });

  test('with one screen: the first opens by itself, the second is not used', async () => {
    const screens = new FakeDisplays();
    await screens.openDisplay('Beamer1');
    screens.plug(1);
    const { view } = screens;
    assert.deepEqual(view.displays.map(display => useOf(display, view)), ['automatic', 'unused']);
    assert.equal(view.displays[0]!.isOpen, false);
    await screens.setSingleScreenMode('Off');
    assert.deepEqual(screens.view.displays.map(display => useOf(display, screens.view)), ['own', 'own']);
  });

  test('a change waits for the end of the song', async () => {
    const screens = new FakeDisplays();
    screens.setInSong(true);
    screens.plug(1);
    assert.deepEqual([screens.view.isSingleScreen, waitsForSongEnd(screens.view)], [false, true]);
    screens.setInSong(false);
    assert.deepEqual([screens.view.isSingleScreen, waitsForSongEnd(screens.view)], [true, false]);
  });

  test('nobody is on both', async () => {
    const screens = new FakeDisplays();
    await screens.assignPlayer(1, 'Beamer2');
    assert.deepEqual(screens.view.displays.map(display => display.playerIds), [[2], [1, 3]]);
    await screens.assignPlayer(1, null);
    assert.deepEqual(screens.view.displays.map(display => display.playerIds), [[2], [3]]);
  });
});
