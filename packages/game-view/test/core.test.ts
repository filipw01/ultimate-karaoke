/** The types of `src/core.ts` are written by hand: do they still say what the Rust sources say? */
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { describe, test } from 'node:test';
import { DIFFICULTIES, START_SPEED } from '../src/core.ts';
import type { LyricLine, Note, NoteBarStyle, NoteTrack, NoteType, LyricsHiding, PlaybackState, PlayerColor, SongTimeline, StageLayer } from '../src/index.ts';
import type { GameMessage, LaneInfo, ScoreMessage, ScoreRow, SongbookCode, ScreenPlayer } from '../src/index.ts';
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
const MESSAGES = 'uk-core/src/screens/messages.rs';
/** Agreed with the core, which has not got them yet. Empty this when it has. */
const AHEAD = ['url', 'codeFullScreen', 'countsAsPlay', 'trend'];
const known = (names: string[]) => names.filter(name => !AHEAD.includes(name));
/** The compiler makes sure that every member of the type is named. */
const members = <T extends string>(all: Record<T, true>) => Object.keys(all).sort();

describe('as in crates/', () => {
  test('enums', () => {
    assert.deepEqual(members<NoteType>({ Normal: true, Golden: true, Freestyle: true, Rap: true, RapGolden: true }), variants('uk-core/src/songs/song.rs', 'NoteType'));
    assert.deepEqual(members<LyricsHiding>({ None: true, LastWord: true, EveryThirdWord: true, EveryOtherWord: true, AllButFirstWord: true, All: true }),
      variants('uk-core/src/game/lyrics_hiding.rs', 'LyricsHiding'));
    assert.deepEqual([...DIFFICULTIES].sort(), variants('uk-core/src/game/difficulty.rs', 'Difficulty'));
    assert.deepEqual(members<PlaybackState>({ Idle: true, Loaded: true, Preview: true, Countdown: true, Playing: true, Paused: true, Score: true }),
      variants('uk-core/src/playback/playback_state.rs', 'PlaybackState'));
    assert.deepEqual(members<StageLayer>({ None: true, BlurredPicture: true, Picture: true, Backdrop: true, Video: true }),
      variants('uk-core/src/playback/stage_view.rs', 'StageLayer'));
    assert.deepEqual(members<NoteBarStyle>({ White: true, Black: true }), variants(MESSAGES, 'NoteBarStyle'));
  });
  test('structs', () => {
    assert.deepEqual(members<keyof Note>({ type: true, startBeat: true, lengthBeats: true, usPitch: true, syllable: true }), fields('uk-core/src/songs/song.rs', 'Note'));
    assert.deepEqual(members<keyof LyricLine>({ startBeat: true, notes: true }), fields('uk-core/src/songs/song.rs', 'LyricLine'));
    assert.deepEqual(members<keyof NoteTrack>({ player: true, lines: true }), fields('uk-core/src/songs/song.rs', 'NoteTrack'));
    assert.deepEqual(members<keyof SongTimeline>({ startSec: true, endSec: true }), fields('uk-core/src/timing/song_timeline.rs', 'SongTimeline'));
  });
  test('the nine messages', () => {
    const player = ['playerId', 'name', 'color'];
    const of = (name: string) => fields(MESSAGES, name).flatMap(field => (field === 'player' ? player : [field])).sort();
    type Of<K extends GameMessage['type']> = Record<Exclude<keyof Extract<GameMessage, { type: K }>, 'type'>, true>;
    const messages: { [K in GameMessage['type']]: Of<K> } = {
      settings: { noteBarStyle: true, hideGridLines: true, reduceEffects: true },
      display: { number: true, players: true, songbook: true, codeFullScreen: true, windowHint: true },
      song: { title: true, artist: true, bpm: true, gapMs: true, timeline: true, voices: true, lanes: true },
      lyrics: { hiding: true },
      stage: { state: true, countdown: true, speedDrop: true, hasVideo: true },
      tick: { atCoreSec: true, displaySec: true, clockSec: true, speed: true, running: true, scores: true, levels: true, beats: true },
      phrase: { lane: true, atSec: true, rating: true, full: true },
      score: { atCoreSec: true, rows: true, stoppedAtSec: true, skippedNotes: true, speed: true, countsAsPlay: true },
      syncTest: { running: true, firstClickCoreSec: true, latencyMs: true },
    };
    const inRust = [...body(MESSAGES, 'enum GameMessage').matchAll(/(\w)(\w*)\((\w+)\)/g)].map(([, first, rest, struct]) => [first!.toLowerCase() + rest!, known(of(struct!))]);
    assert.deepEqual(Object.fromEntries(inRust), Object.fromEntries(Object.entries(messages).map(([type, all]) => [type, known(Object.keys(all).sort())])));

    assert.deepEqual(members<keyof ScreenPlayer>({ playerId: true, name: true, color: true }), of('ScreenPlayer'));
    assert.deepEqual(members<keyof LaneInfo>({ playerId: true, name: true, color: true, voice: true, micDelayMs: true }), of('Lane'));
    const row = members<keyof ScoreRow>({ playerId: true, name: true, color: true, score: true, possibleScore: true, place: true, difficulty: true, trend: true });
    assert.deepEqual(known(row), known(of('ScoreRow')));
    assert.deepEqual(known(members<keyof SongbookCode>({ qr: true, url: true, pin: true })), known(of('SongbookCode')));
  });
  test('what a speed round falls back to', () =>
    assert.equal(Number(/START_SPEED: f64 = ([\d.]+)/.exec(source('uk-core/src/timing/speed_round.rs'))![1]), START_SPEED));
  test('the players\' colours', () => {
    const [, colors] = /COLORS: \[&str; 4\] = \[([^\]]*)\]/.exec(source('uk-core/src/players/player_config.rs'))!;
    assert.deepEqual(members<PlayerColor>({ blue: true, red: true, green: true, yellow: true }), [...colors!.matchAll(/"(\w+)"/g)].map(m => m[1]!).sort());
  });
});

test('every text is one of Ultrastar DJ\'s', () => {
  const texts = JSON.parse(readFileSync(new URL('../demo/texts.en.json', import.meta.url), 'utf8')) as Record<string, string>;
  const asked = new Set<string>();
  const t = (key: string) => (asked.add(key), key);
  const display: GameMessage = { type: 'display', number: 1, players: [], windowHint: true, codeFullScreen: false, songbook: { qr: [[true]], url: 'http://a', pin: '1' } };
  const song = songOf([track(line(note(0, 20)))], [laneOf(1)]);
  const score: ScoreMessage = {
    type: 'score', atCoreSec: 0, stoppedAtSec: 5, skippedNotes: true, speed: 0.5, countsAsPlay: true,
    rows: DIFFICULTIES.map((difficulty, i) => ({ playerId: i, name: '', color: 'blue', score: 0, possibleScore: 0, place: 0, difficulty, trend: { shares: [0.5, 0.6].slice(i), endsWithThisSong: true } })),
  };
  for (const state of ['Idle', 'Preview', 'Paused', 'Score'] as const) frame(screenAfter(display, song, score, tickAt(1), stageOf(state)), 9, { t });
  frame(screenAfter(song, { ...score, countsAsPlay: false }, stageOf('Score')), 9, { t });
  frame(screenAfter({ ...display, codeFullScreen: true }), 0, { t });
  frame(screenAfter(song, stageOf('Playing', { speedDrop: 3 }), tickAt(1)), 1, { t });
  for (const rating of [6, 7, 8]) {
    frame(screenAfter(song, stageOf('Playing'), tickAt(1), { type: 'phrase', lane: 0, atSec: 0.9, rating, full: false }), 1, { t });
  }
  frame(screenAfter({ type: 'syncTest', running: true, firstClickCoreSec: null, latencyMs: 0 }), 0, { t });
  assert.deepEqual([...asked].sort(), Object.keys(texts).sort());
});
