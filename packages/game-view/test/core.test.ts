/** The types of `src/core.ts` are written by hand: do they still say what the Rust sources say? */
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { describe, test } from 'node:test';
import type { LyricLine, Note, NoteBarStyle, NoteTrack, NoteType, PlaybackMode, PlaybackState, PlayerColor, SongTimeline, StageLayer } from '../src/index.ts';
import type { GameMessage } from '../src/index.ts';
import { frame, laneOf, line, note, screenAfter, songOf, stageOf, tickAt, track } from './helpers.ts';

const source = (path: string) => readFileSync(new URL(`../../../crates/${path}`, import.meta.url), 'utf8').replace(/^\s*\/\/.*$/gm, '');
const body = (path: string, head: string) => {
  const found = new RegExp(`pub ${head} \\{([^}]*)\\}`).exec(source(path));
  assert.ok(found, `${head} in ${path}`);
  return found[1]!;
};
const variants = (path: string, name: string) => [...body(path, `enum ${name}`).matchAll(/^\s*(\w+),/gm)].map(m => m[1]!).sort();
const fields = (path: string, name: string) =>
  [...body(path, `struct ${name}`).matchAll(/(?:rename = "(\w+)"\)\]\s*)?pub (\w+):/g)]
    .map(m => m[1] ?? m[2]!.replace(/_(\w)/g, (_, letter: string) => letter.toUpperCase())).sort();
/** The compiler makes sure that every member of the type is named. */
const members = <T extends string>(all: Record<T, true>) => Object.keys(all).sort();

describe('as in crates/', () => {
  test('enums', () => {
    assert.deepEqual(members<NoteType>({ Normal: true, Golden: true, Freestyle: true, Rap: true, RapGolden: true }), variants('uk-core/src/songs/song.rs', 'NoteType'));
    assert.deepEqual(members<PlaybackMode>({ Normal: true, NoLyrics: true, FirstWord: true, WordBlackout: true, SpeedRound: true }),
      variants('uk-core/src/game/playback_mode.rs', 'PlaybackMode'));
    assert.deepEqual(members<PlaybackState>({ Idle: true, Loaded: true, Preview: true, Countdown: true, Playing: true, Paused: true, Score: true }),
      variants('uk-core/src/playback/playback_state.rs', 'PlaybackState'));
    assert.deepEqual(members<StageLayer>({ None: true, BlurredPicture: true, Picture: true, Backdrop: true, Video: true }),
      variants('uk-core/src/playback/stage_view.rs', 'StageLayer'));
    assert.deepEqual(members<NoteBarStyle>({ White: true, Black: true }), variants('uk-store/src/documents.rs', 'NoteBarStyle'));
  });
  test('structs', () => {
    assert.deepEqual(members<keyof Note>({ type: true, startBeat: true, lengthBeats: true, usPitch: true, syllable: true }), fields('uk-core/src/songs/song.rs', 'Note'));
    assert.deepEqual(members<keyof LyricLine>({ startBeat: true, notes: true }), fields('uk-core/src/songs/song.rs', 'LyricLine'));
    assert.deepEqual(members<keyof NoteTrack>({ player: true, lines: true }), fields('uk-core/src/songs/song.rs', 'NoteTrack'));
    assert.deepEqual(members<keyof SongTimeline>({ startSec: true, endSec: true }), fields('uk-core/src/timing/song_timeline.rs', 'SongTimeline'));
  });
  test('the players\' colours', () => {
    const [, colors] = /COLORS: \[&str; 4\] = \[([^\]]*)\]/.exec(source('uk-core/src/players/player_config.rs'))!;
    assert.deepEqual(members<PlayerColor>({ blue: true, red: true, green: true, yellow: true }), [...colors!.matchAll(/"(\w+)"/g)].map(m => m[1]!).sort());
  });
});

test('every text is one of Ultrastar DJ\'s', () => {
  const texts = JSON.parse(readFileSync(new URL('../demo/texts.en.json', import.meta.url), 'utf8')) as Record<string, string>;
  const asked = new Set<string>();
  const t = (key: string) => (asked.add(key), key);
  const display: GameMessage = { type: 'display', number: 1, players: [], windowHint: true, songbook: { qr: [[true]], pin: '1' } };
  const song = songOf([track(line(note(0, 20)))], [laneOf(1)]);
  const score: GameMessage = { type: 'score', atCoreSec: 0, rows: [], stoppedAtSec: 5, speed: 0.5 };
  for (const state of ['Idle', 'Preview', 'Paused', 'Score'] as const) frame(screenAfter(display, song, score, tickAt(1), stageOf(state)), 1, { t });
  for (const rating of [6, 7, 8]) {
    frame(screenAfter(song, stageOf('Playing'), tickAt(1), { type: 'phrase', lane: 0, atSec: 0.9, rating, full: false }), 1, { t });
  }
  frame(screenAfter({ type: 'syncTest', running: true, firstClickCoreSec: null, latencyMs: 0 }), 0, { t });
  assert.deepEqual([...asked].sort(), Object.keys(texts).sort());
});
