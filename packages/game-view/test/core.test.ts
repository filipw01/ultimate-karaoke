/** The types of `src/core.ts` are written by hand: do they still say what the Rust sources say? */
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { describe, test } from 'node:test';
import { DIFFICULTIES, MIC_MARKS, PLAYER_COLORS, START_SPEED } from '../src/core.ts';
import type { LyricLine, Note, NoteBarStyle, NoteTrack, NoteType, LyricsHiding, PlaybackState, SongTimeline, StageLayer } from '../src/index.ts';
import type { GameMessage, LaneInfo, Standing, NextSong, ScoreMessage, ScoreRow, ScoreGraph, SongbookCode, ScreenPlayer } from '../src/index.ts';
import { frame, laneOf, line, note, screenAfter, songOf, stageOf, tickAt, track } from './helpers.ts';

const source = (path: string) => readFileSync(new URL(`../../../crates/${path}`, import.meta.url), 'utf8').replace(/^\s*\/\/.*$/gm, '');
const body = (path: string, head: string) => {
  const found = new RegExp(`pub ${head} \\{([^}]*)\\}`).exec(source(path));
  assert.ok(found, `${head} in ${path}`);
  return found[1]!;
};
const variants = (path: string, name: string) => [...body(path, `enum ${name}`).matchAll(/^\s*(\w+),/gm)].map(m => m[1]!).sort();
const fields = (path: string, name: string) =>
  [...body(path, `struct ${name}`).replace(/#\[serde\(skip\)\]\s*pub .*$/gm, "").matchAll(/(?:rename = "(\w+)"\)\]\s*)?pub (\w+):/g)]
    .map(m => m[1] ?? m[2]!.replace(/_(\w)/g, (_, letter: string) => letter.toUpperCase())).sort();
const MESSAGES = 'uk-core/src/screens/messages.rs';
/** The singing screen's fields (Phase S1), until the core sends them: left out here while the Rust sources lack them. */
const COMING = ['micName', 'mark', 'hideNotes', 'hidePoints', 'nextTitle'];
const inRust = (field: string) => !COMING.includes(field) || new RegExp(`pub ${field.replace(/[A-Z]/g, c => `_${c.toLowerCase()}`)}:`).test(source(MESSAGES));
/** The compiler makes sure that every member of the type is named. */
const members = <T extends string>(all: Record<T, true>) => Object.keys(all).filter(inRust).sort();

describe('as in crates/', () => {
  test('enums', () => {
    assert.deepEqual(members<NoteType>({ Normal: true, Golden: true, Freestyle: true, Rap: true, RapGolden: true }), variants('uk-core/src/songs/song.rs', 'NoteType'));
    assert.deepEqual(members<LyricsHiding>({ None: true, LastWord: true, EveryThirdWord: true, EveryOtherWord: true, AllButFirstWord: true, All: true }),
      variants('uk-core/src/game/lyrics_hiding.rs', 'LyricsHiding'));
    assert.deepEqual([...DIFFICULTIES].sort(), variants('uk-core/src/game/difficulty.rs', 'Difficulty'));
    assert.deepEqual(members<PlaybackState>({ Idle: true, Loaded: true, Countdown: true, Playing: true, Paused: true, Score: true }),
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
    const player = ['playerId', 'name', 'micName', 'color', 'mark', 'phone'].filter(inRust);
    const of = (name: string) => fields(MESSAGES, name).flatMap(field => (field === 'player' ? player : [field])).sort();
    type Of<K extends GameMessage['type']> = Record<Exclude<keyof Extract<GameMessage, { type: K }>, 'type'>, true>;
    const messages: { [K in GameMessage['type']]: Of<K> } = {
      settings: { noteBarStyle: true, hideGridLines: true, reduceEffects: true },
      display: { players: true, songbook: true },
      song: { title: true, artist: true, bpm: true, gapMs: true, timeline: true, voices: true, lanes: true, hideNotes: true, hidePoints: true, nextTitle: true },
      lyrics: { hiding: true },
      stage: { state: true, countdown: true, speedDrop: true, hasVideo: true },
      tick: { atCoreSec: true, displaySec: true, clockSec: true, speed: true, running: true, scores: true, levels: true, silent: true, beats: true },
      phrase: { lane: true, atSec: true, rating: true, full: true },
      score: { atCoreSec: true, rows: true, stoppedAtSec: true, skippedNotes: true, speed: true, countsAsPlay: true, graph: true, tonight: true, next: true },
      syncTest: { running: true, firstClickCoreSec: true, latencyMs: true },
    };
    const sent = [...body(MESSAGES, 'enum GameMessage').matchAll(/(\w)(\w*)\((\w+)\)/g)].map(([, first, rest, struct]) => [first!.toLowerCase() + rest!, of(struct!)]);
    assert.deepEqual(Object.fromEntries(sent), Object.fromEntries(Object.entries(messages).map(([type, all]) => [type, members(all as Record<string, true>)])));

    const screenPlayer = { playerId: true, name: true, micName: true, color: true, mark: true, phone: true } as const;
    assert.deepEqual(members<keyof ScreenPlayer>(screenPlayer), of('ScreenPlayer'));
    assert.deepEqual(members<keyof LaneInfo>({ ...screenPlayer, voice: true, voiceName: true, micDelayMs: true }), of('Lane'));
    const row = members<keyof ScoreRow>({ ...screenPlayer, score: true, possibleScore: true, place: true, difficulty: true, points: true, rating: true, notesHitPercent: true, goldenHit: true, goldenTotal: true, bestLine: true, bestLineRating: true, voice: true, voiceName: true });
    assert.deepEqual(row, of('ScoreRow'));
    assert.deepEqual(members<keyof Standing>({ name: true, color: true, mark: true, score: true }), of('Standing'));
    assert.deepEqual(members<keyof NextSong>({ title: true, artist: true, singers: true }), of('NextSong'));
    assert.deepEqual(members<keyof ScoreGraph>({ startSec: true, endSec: true, atSec: true, skipped: true }), fields('uk-core/src/screens/score_graph.rs', 'ScoreGraph'));
    assert.deepEqual(members<keyof SongbookCode>({ qr: true, pin: true }), of('SongbookCode'));
  });
  test('what a speed round falls back to', () =>
    assert.equal(Number(/START_SPEED: f64 = ([\d.]+)/.exec(source('uk-core/src/timing/speed_round.rs'))![1]), START_SPEED));
  test('the microphones\' colours and marks', () => {
    const config = 'uk-core/src/players/player_config.rs';
    const lower = (names: string[]) => names.map(name => name.toLowerCase());
    // Until the core has its eight colours, its four.
    const colors = /enum MicColor/.test(source(config)) ? lower(variants(config, 'MicColor'))
      : [.../COLORS: \[&str; 4\] = \[([^\]]*)\]/.exec(source(config))![1]!.matchAll(/"(\w+)"/g)].map(m => m[1]!);
    assert.deepEqual([...PLAYER_COLORS].slice(0, colors.length).sort(), colors.sort());
    if (/enum MicMark/.test(source(config))) assert.deepEqual([...MIC_MARKS].sort(), lower(variants(config, 'MicMark')).sort());
  });
});

test('every TV text exists in English and Polish', () => {
  const read = (file: string) => JSON.parse(readFileSync(new URL(file, import.meta.url), 'utf8')) as Record<string, string>;
  const asked = new Set<string>();
  const t = (key: string) => (asked.add(key), key);
  const display: GameMessage = { type: 'display', players: [], songbook: { qr: [[true]], pin: '1' } };
  const song = songOf([track(line(note(0, 20)))], [laneOf(1)], { nextTitle: 'Next' });
  frame(screenAfter({ ...song, voices: [...song.voices, ...song.voices] }, stageOf('Playing'), tickAt(1)), 1, { t });
  const score: ScoreMessage = {
    type: 'score', atCoreSec: 0, stoppedAtSec: 5, skippedNotes: true, speed: 0.5, countsAsPlay: true, graph: { startSec: 0, endSec: 60, atSec: [0, 30, 60], skipped: [[0, 30]] },
    rows: DIFFICULTIES.map((difficulty, i) => ({ playerId: i, name: '', micName: '', color: 'blue', mark: 'plain', score: 0, possibleScore: 0, place: 0, difficulty, points: [0, 0, 0] })),
  };
  for (const state of ['Idle', 'Paused', 'Score'] as const) frame(screenAfter(display, song, score, tickAt(1), stageOf(state)), 9, { t });
  frame(screenAfter(song, { ...score, countsAsPlay: false }, stageOf('Score')), 9, { t });
  frame(screenAfter(song, stageOf('Playing', { speedDrop: 3 }), tickAt(1)), 1, { t });
  for (const rating of [6, 7, 8]) {
    frame(screenAfter(song, stageOf('Playing'), tickAt(1), { type: 'phrase', lane: 0, atSec: 0.9, rating, full: false }), 1, { t });
  }
  // From five singers on
  const many = Array.from({ length: 5 }, (_, i) => ({ ...score.rows[0]!, voice: i % 2, notesHitPercent: 50, goldenTotal: 2, goldenHit: 1, bestLine: 1 }));
  frame(screenAfter(song, { ...score, rows: many }, stageOf('Score')), 9, { t });
  frame(screenAfter({ type: 'syncTest', running: true, firstClickCoreSec: null, latencyMs: 0 }), 0, { t });
  frame(screenAfter(song, { ...score, rows: [] }, stageOf('Score')), 9, { t });
  for (let rating = 0; rating <= 8; rating++) {
    frame(screenAfter(song, { ...score, tonight: [{ name: 'A', color: 'blue', mark: 'plain', score: 2 }],
      next: { title: 'Next', artist: '', singers: [] },
      rows: [{ ...score.rows[0]!, rating, bestLine: 1, bestLineRating: rating, goldenTotal: 2, goldenHit: 1 }] }, stageOf('Score')), 9, { t });
  }
  for (const lang of ['en', 'pl']) {
    const results = read('../languages/' + lang + '.json');
    const texts = { ...read('../../../languages/' + lang + '.json'), ...results };
    assert.deepEqual([...asked].filter(key => !texts[key]), []);
    assert.deepEqual(Object.keys(results).filter(key => !asked.has(key)), []);
  }
});
