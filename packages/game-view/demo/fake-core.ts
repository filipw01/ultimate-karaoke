/** Plays the Rust core: a song from a fixture, singers who hit most notes, and the messages of `src/messages.ts`. No sound. */
import { chartHeaders, isNote, parseUltrastar, singerNames } from '@uk/chart';
import { DIFFICULTIES, endBeat, endBeatOf, isRap, isScorable } from '../src/core.ts';
import type { GameMessage, LaneInfo, LyricLine, Note, NoteTrack, NoteType, LyricsHiding, PlaybackState, ScoreRow, ScoreMessage, ScreenPlayer } from '../src/index.ts';

type Mic = Omit<ScreenPlayer, 'playerId'>;
/** As in docs/ui/tv-singing.html: two pairs of microphones that look alike; and the other colours and marks. */
const MICS: Readonly<Record<string, readonly Mic[]>> = {
  drawing: [
    { name: 'Ania', micName: 'Blue', color: 'blue', mark: 'plain' }, { name: 'Michał', micName: 'Red', color: 'red', mark: 'plain' },
    { name: 'Ola', micName: 'Blue, taped', color: 'blue', mark: 'striped' }, { name: 'Red, taped', micName: 'Red, taped', color: 'red', mark: 'striped' },
  ],
  others: [
    { name: 'Zosia', micName: 'Violet', color: 'violet', mark: 'dotted' }, { name: 'Jan', micName: 'Orange', color: 'orange', mark: 'ring' },
    { name: 'Ewa', micName: 'White', color: 'white', mark: 'plain' }, { name: 'Pink, dotted', micName: 'Pink, dotted', color: 'pink', mark: 'dotted' },
  ],
};
const TICK_SEC = 1 / 20;
const MIC_DELAYS_MS = [140, 220, 90, 340];

/** Invented lines in scripts that need their own fonts. */
const SCRIPTS = [
  'Za|żół|ć |gę|ślą |jaźń |i |śpie|waj |do |ra|na', 'ね|こ|の|う|た|を|う|た|お|う|よ', 'बिल्|ली |गा|ती |है |रा|त |को |क्षि|तिज |पर',
  'แมว|ร้อง|เพลง|น้ำ|ตา|ไหล|ทุก|คืน|ที่|นี่', 'القط |يغ|ني |في |الل|يل |مع |القم|ر', 'Six|teen |kit|tens |sing |a |song |a|bout |the |sil|ver |moon',
];
const TYPES: readonly NoteType[] = ['Normal', 'Normal', 'Normal', 'Golden', 'Normal', 'Normal', 'Golden', 'Normal', 'Normal', 'Normal', 'Rap', 'Freestyle'];

const scriptLine = (text: string, n: number, at: number): LyricLine => ({
  startBeat: at,
  notes: text.split('|').map((syllable, i) =>
    ({ type: TYPES[(i + n) % TYPES.length]!, startBeat: at + i * 4, lengthBeats: 3 + ((i + n) % 3 === 0 ? 1 : 0), usPitch: (i * 5 + n * 3) % 13, syllable })),
});

/** A fixture's voices, as the core would have read them. */
function voicesOf(text: string): NoteTrack[] {
  const typeOf = (n: { isRap?: boolean; isGolden?: boolean; isFreestyle?: boolean }): NoteType =>
    n.isFreestyle ? 'Freestyle' : n.isRap ? (n.isGolden ? 'RapGolden' : 'Rap') : n.isGolden ? 'Golden' : 'Normal';
  return text.split(/^P(?=\d$)/m).slice(text.includes('\nP1\n') ? 1 : 0).map((part, player) => {
    const lines: { startBeat: number; notes: Note[] }[] = [{ startBeat: 0, notes: [] }];
    for (const element of parseUltrastar(part)) {
      if (!isNote(element)) lines.push({ startBeat: element.startBeat, notes: [] });
      else lines.at(-1)!.notes.push({
        type: typeOf(element), startBeat: element.startBeat, lengthBeats: element.duration, usPitch: element.pitch % 60, syllable: element.syllable,
      });
    }
    return { player, lines: lines.filter(l => l.notes.length) };
  });
}

const moved = (line: LyricLine, by: number): LyricLine =>
  ({ startBeat: line.startBeat + by, notes: line.notes.map(n => ({ ...n, startBeat: n.startBeat + by })) });

/** The fixture again and again; with `scripts` a line of another script after each round. */
function longSong(text: string, scripts: boolean): NoteTrack[] {
  const every = scripts ? 100 : 60;
  return voicesOf(text).map(voice => ({
    ...voice,
    lines: SCRIPTS.flatMap((script, i) => [
      ...voice.lines.map(line => moved(line, i * every)),
      ...(scripts ? [scriptLine(script, i, i * every + 42)] : []),
    ]),
  }));
}

const points = (note: Note): number => (isScorable(note) ? (note.type.endsWith('olden') ? 2 : 1) : 0);
const pointsOf = (notes: readonly Note[]): number => notes.reduce((sum, n) => sum + points(n) * n.lengthBeats, 0);

/** Made up: player 1 has sung nine songs, the others fewer, player 4 none. */
const pastShares = (playerId: number): number[] =>
  [[0.62, 0.71, 0.58, 0.8, 0.77, 0.84, 0.69, 0.88, 0.91], [0.35, 0.52, 0.48], [0.74, 0.7, 0.73, 0.71, 0.76, 0.75], []][playerId - 1] ?? [];

interface Singer { readonly lane: LaneInfo; readonly track: NoteTrack; readonly right: Set<number>; told: number; phrase: number }

export interface FakeCore {
  readonly state: PlaybackState;
  /** Moves the time on and sends what is due. */
  run(nowSec: number): void;
  load(song: string, players: number, mics?: string): void;
  /** Blind mode: sent with the song again, as the core does. */
  setBlind(hideNotes: boolean, hidePoints: boolean): void;
  go(state: PlaybackState): void;
  pause(): void;
  setHiding(hiding: LyricsHiding): void;
  /** What a speed round shows before its speed falls back. */
  dropSpeed(): void;
  setSpeed(speed: number): void;
  setVideo(on: boolean): void;
  finish(): void;
  jumpTo(sec: number): void;
}

export function createFakeCore(fixtures: Record<string, string>, send: (message: GameMessage) => void): FakeCore {
  const gapMs = 4000;
  const bpm = 100;
  const beatSec = 15 / bpm;
  let state: PlaybackState = 'Idle';
  let hasVideo = true;
  let voices: NoteTrack[] = [];
  let title = '';
  let singers: Singer[] = [];
  let endSec = 0;
  let speed = 1;
  let hasJumped = false;
  let songSec = 0;
  let now = 0;
  let sinceSec = 0;
  let tickDue = 0;
  let count = 0;
  let dropAtSec = 0;
  let speedDrop = 0;
  let blind = { hideNotes: false, hidePoints: false };

  const beatAt = (sec: number) => (sec - gapMs / 1000) / beatSec;
  const stage = () => send({ type: 'stage', state, countdown: count, speedDrop, hasVideo: hasVideo && (state === 'Playing' || state === 'Paused') });
  const scoreOf = ({ track, right }: Singer, notes = track.lines.flatMap(l => l.notes), all = pointsOf(notes)) =>
    Math.round((10_000 * notes.reduce((sum, n) => sum + points(n) * Array.from({ length: n.lengthBeats }, (_, i) => right.has(n.startBeat + i)).filter(Boolean).length, 0)) / all);

  /** What was sung is told again with the next tick. */
  const song = () => {
    singers = singers.map(s => ({ ...s, right: new Set(), told: -Infinity, phrase: 0 }));
    send({
      type: 'song', title, artist: 'The Test Cats', bpm, gapMs, timeline: { startSec: 0, endSec }, voices, lanes: singers.map(s => s.lane),
      ...blind, nextTitle: 'Houdini',
    });
  };

  /** Player 1 is nearly perfect, the others less so. Sorted out by note, so every run is the same. */
  const sung = (note: Note, beat: number, player: number): { correct: boolean; rowPitch: number } | null => {
    const luck = (note.startBeat * 7 + player * 5) % 10;
    if (isRap(note) || note.type === 'Freestyle') return luck < 8 ? { correct: true, rowPitch: note.usPitch } : null;
    const late = beat === note.startBeat && luck % 3 === 1 && player > 1;
    if (luck >= 11 - player || late) return luck === 9 ? null : { correct: false, rowPitch: note.usPitch + (luck % 2 ? 3 : -2) };
    return { correct: true, rowPitch: note.usPitch };
  };

  const tick = () => {
    const beats: number[] = [];
    for (const [i, singer] of singers.entries()) {
      const sungBeat = Math.floor(beatAt(songSec - (singer.lane.micDelayMs / 1000) * speed));
      for (const note of singer.track.lines.flatMap(l => l.notes)) {
        for (let beat = Math.max(note.startBeat, singer.told + 1); beat < Math.min(endBeatOf(note), sungBeat + 1); beat++) {
          const result = sung(note, beat, i + 1);
          if (!result) continue;
          if (result.correct) singer.right.add(beat);
          beats.push(i, beat, result.correct ? 1 : 0, result.rowPitch);
        }
      }
      singer.told = sungBeat;
    }
    const levelOf = (s: Singer) => (s.track.lines.some(l => l.notes.some(n => s.told >= n.startBeat && s.told < endBeatOf(n))) ? 0.8 : 0);
    send({
      type: 'tick', atCoreSec: now, displaySec: songSec, clockSec: songSec, speed, running: state === 'Playing', beats,
      scores: singers.map(s => scoreOf(s)), levels: singers.map(levelOf),
    });
    for (const [lane, s] of singers.entries()) {
      for (let line = s.track.lines[s.phrase]; line && endBeat(line) <= s.told; line = s.track.lines[++s.phrase]) {
        const share = scoreOf(s, [...line.notes]) / 10_000;
        const rating = Math.round(share * 8);
        if (rating >= 6) send({ type: 'phrase', lane, atSec: songSec, rating, full: share === 1 });
      }
    }
  };

  let result: ScoreMessage | undefined;
  const score = () => {
    const stopped = songSec < endSec - 0.1;
    const countsAsPlay = songSec >= endSec / 2;
    const rows = singers.map((s): Omit<ScoreRow, 'place'> => {
      const all = s.track.lines.flatMap(l => l.notes);
      const possibleScore = Math.round((10_000 * pointsOf(all.filter(n => endBeatOf(n) <= s.told))) / pointsOf(all));
      const shares = [...pastShares(s.lane.playerId), ...(countsAsPlay ? [possibleScore ? Math.min(1, scoreOf(s) / possibleScore) : 0] : [])];
      const notes = all.filter(n => isScorable(n) && endBeatOf(n) <= s.told);
      const gold = notes.filter(n => n.type === 'Golden' || n.type === 'RapGolden');
      const hit = (n: Note) => scoreOf(s, [n]) >= 5000;
      const best = s.track.lines.map((l, i) => ({ line: i + 1, end: endBeat(l), score: scoreOf(s, [...l.notes]) }))
        .filter(l => l.end <= s.told && Number.isFinite(l.score)).sort((a, b) => b.score - a.score)[0];
      return { ...s.lane, voice: voices.length > 1 ? s.lane.voice : null,
        notesHitPercent: notes.length ? Math.round(notes.filter(hit).length / notes.length * 100) : null,
        goldenTotal: gold.length, goldenHit: gold.filter(hit).length,
        rating: possibleScore ? Math.round(Math.min(1, scoreOf(s) / possibleScore) * 8) : null,
        bestLine: best?.line ?? null, bestLineRating: best ? Math.round(best.score / 1250) : null,
        score: scoreOf(s), difficulty: DIFFICULTIES[(s.lane.playerId - 1) % 3]!, possibleScore, trend: { shares, endsWithThisSong: countsAsPlay } };
    });
    const place = (points: number) => (points > 0 ? 1 + rows.filter(r => r.score > points).length : 0);
    result = {
      tonight: MICS.drawing!.map((mic, i) => ({ ...mic, score: [25310, 19870, 15540, 8200][i]! })),
      next: { title: 'Houdini', artist: 'Dua Lipa', singers: ['Ola'] }, nextInSec: 15,
      type: 'score', atCoreSec: now, speed, skippedNotes: hasJumped, countsAsPlay, stoppedAtSec: stopped ? songSec : null,
      rows: rows.map(r => ({ ...r, place: place(r.score) > 3 ? 0 : place(r.score) })),
    };
    send(result);
  };

  const go = (next: PlaybackState) => {
    if (next === 'Playing' && state !== 'Paused') {
      songSec = 0;
      hasJumped = false;
      song();
    }
    speedDrop = dropAtSec = 0;
    if (next === 'Score') score();
    state = next;
    sinceSec = now;
    tickDue = now;
    count = next === 'Countdown' ? 3 : 0;
    stage();
    if (next === 'Playing' || next === 'Paused') tick();
  };

  return {
    get state() { return state; },
    run(nowSec) {
      const passed = Math.min(0.1, nowSec - now);
      now = nowSec;
      if (state === 'Score' && result) {
        const nextInSec = Math.max(0, 15 - Math.floor(now - sinceSec));
        if (nextInSec !== result.nextInSec) send(result = { ...result, nextInSec });
      }
      if (state === 'Preview' && now - sinceSec > 4) go('Countdown');
      else if (state === 'Countdown') {
        const left = 3 - Math.floor(now - sinceSec);
        if (left <= 0) go('Playing');
        else if (left !== count) {
          count = left;
          stage();
        }
      } else if (state === 'Playing') {
        songSec += passed * speed;
        const left = Math.max(0, Math.ceil(dropAtSec - now));
        if (left !== speedDrop) {
          speedDrop = left;
          stage();
        }
        if (songSec >= endSec) go('Score');
        else if (now >= tickDue) {
          tick();
          tickDue = Math.max(tickDue + TICK_SEC, now);
        }
      }
    },
    load(name, players, mics = 'drawing') {
      title = name === 'note-types' ? 'All Five Kinds' : 'Two Of Us Cats';
      const { p1, p2 } = singerNames(chartHeaders(fixtures[name]!));
      voices = longSong(fixtures[name]!, name === 'note-types');
      singers = MICS[mics]!.slice(0, players).map((mic, i) => {
        const voice = i % voices.length;
        const part = voice === 0 ? p1 : p2;
        const voiceName = voices.length > 1 && part !== `Singer ${voice + 1}` ? part : null;
        return { lane: { playerId: i + 1, ...mic, voice, voiceName, micDelayMs: MIC_DELAYS_MS[i]! }, track: voices[voice]!, right: new Set(), told: -Infinity, phrase: 0 };
      });
      endSec = gapMs / 1000 + Math.max(...voices.map(v => endBeat(v.lines.at(-1)!))) * beatSec + 4;
      songSec = 0;
      const qr = Array.from({ length: 33 }, (_, y) => Array.from({ length: 33 }, (_, x) => x > 3 && y > 3 && x < 29 && y < 29 && (x * 7 + y * 13 + x * y) % 3 === 0));
      send({ type: 'display', players: singers.map(s => s.lane), songbook: { qr, pin: '4711' } });
      song();
      go('Idle');
    },
    go,
    pause: () => (state === 'Playing' ? go('Paused') : state === 'Paused' ? go('Playing') : undefined),
    setHiding: hiding => send({ type: 'lyrics', hiding }),
    setBlind(hideNotes, hidePoints) {
      blind = { hideNotes, hidePoints };
      song();
      if (state === 'Playing' || state === 'Paused') tick();
    },
    dropSpeed() {
      if (state === 'Playing') dropAtSec = now + 3;
    },
    setSpeed(next) {
      speed = next;
      if (state === 'Playing' || state === 'Paused') tick();
    },
    setVideo(on) {
      hasVideo = on;
      stage();
    },
    finish() {
      go('Playing');
      songSec = endSec;
      tick();
      go('Score');
    },
    jumpTo(sec) {
      hasJumped = true;
      songSec = sec;
      if (state === 'Playing' || state === 'Paused') tick();
    },
  };
}
