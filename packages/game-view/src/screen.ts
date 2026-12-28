/** All the view knows. Messages change it, frames only read it (and move the meters on). */
import { MIC_MARKS, PLAYER_COLORS } from './core.ts';
import type { LyricsHiding } from './core.ts';
import { METER_BARS, moveMeter } from './effects.ts';
import type { Voice } from './lyrics.ts';
import { voicesOf } from './lyrics.ts';
import type {
  DisplayMessage, GameMessage, ScoreMessage, SettingsMessage, SongMessage, StageMessage, SyncTestMessage, TickMessage,
} from './messages.ts';
import type { PlayerColor } from './core.ts';
import { PAIRS_FROM, rowPlan } from './rows.ts';
import type { RowPlan } from './rows.ts';
import { SCORE_SETTLED_SEC } from './score.ts';
import { createLane, singBeat } from './sung.ts';
import type { SungLane } from './sung.ts';

export interface SongOnScreen {
  readonly info: SongMessage;
  readonly lanes: readonly SungLane[];
  readonly voices: readonly Voice<PlayerColor>[];
  readonly meters: readonly number[][];
  /** Who stands where from five singers on; fixed for the song. `null`: up to four, below each other. */
  readonly plan: RowPlan | null;
  /** The same when both voices of a duet are sung, from two singers on: their words are apart. */
  readonly apart: RowPlan | null;
}

export interface GameScreen {
  settings: Omit<SettingsMessage, 'type'>;
  display: Omit<DisplayMessage, 'type'>;
  stage: Omit<StageMessage, 'type'>;
  hiding: LyricsHiding;
  song: SongOnScreen | null;
  tick: TickMessage | null;
  score: ScoreMessage | null;
  syncTest: SyncTestMessage | null;
  metersAtSec: number;
  /** Since when a video is on the screen; the ground fades out over it. `null`: none. */
  videoSinceSec: number | null;
  /** The last frame showed the ground. */
  showsGround: boolean;
}

/** Before any message: the start view. */
export const createScreen = (): GameScreen => ({
  settings: { noteBarStyle: 'Black', hideGridLines: false, reduceEffects: false },
  display: { players: [], songbook: null },
  stage: { state: 'Idle', countdown: 0, speedDrop: 0, hasVideo: false },
  hiding: 'None', song: null, tick: null, score: null, syncTest: null, metersAtSec: 0, videoSinceSec: null, showsGround: false,
});

/** Takes in one message. */
export function receive(screen: GameScreen, message: GameMessage): void {
  switch (message.type) {
    case 'settings': screen.settings = message; break;
    case 'display': screen.display = message; break;
    case 'stage': screen.stage = message; break;
    case 'lyrics': screen.hiding = message.hiding; break;
    case 'score': screen.score = message; break;
    case 'syncTest': screen.syncTest = message.running ? message : null; break;
    case 'song': startSong(screen, message); break;
    case 'tick': takeTick(screen, message); break;
    case 'phrase': {
      const lane = screen.song?.lanes[message.lane];
      if (lane) lane.rated = message;
    }
  }
}

/** A core from before the singing screen of Phase S sends no microphone and no blind mode: these are their defaults. */
const completed = (message: SongMessage): SongMessage => ({
  ...message,
  hideNotes: message.hideNotes ?? false,
  hidePoints: message.hidePoints ?? false,
  nextTitle: message.nextTitle ?? null,
  lanes: message.lanes.map(lane => ({
    ...lane, micName: lane.micName ?? '', mark: (MIC_MARKS as readonly string[]).includes(lane.mark) ? lane.mark : 'plain',
    color: (PLAYER_COLORS as readonly string[]).includes(lane.color) ? lane.color : 'blue',
  })),
});

function startSong(screen: GameScreen, message: SongMessage): void {
  const info = completed(message);
  const lanes = info.lanes.map(lane => {
    const track = info.voices[lane.voice];
    if (!track) throw new Error(`Player ${lane.playerId} sings voice ${lane.voice}, but the song has ${info.voices.length}`);
    return createLane(lane, track);
  });
  const rows = rowPlan(info.lanes.map(lane => lane.voice));
  const plan = lanes.length < PAIRS_FROM ? null : rows, apart = rows.apart ? rows : null;
  // The first voice's words are above, whoever sings it.
  const byVoice = plan || apart ? [...info.lanes].sort((a, b) => a.voice - b.voice) : info.lanes;
  screen.song = { info, lanes, voices: voicesOf(byVoice, info.voices), meters: lanes.map(() => Array<number>(METER_BARS).fill(0)), plan, apart };
  screen.tick = null;
}

function takeTick(screen: GameScreen, tick: TickMessage): void {
  const { song } = screen;
  if (!song) return;
  // What the first tick tells was sung before: it is drawn settled.
  const atSec = screen.tick ? tick.displaySec : -Infinity;
  const { beats } = tick;
  for (let i = 0; i + 3 < beats.length; i += 4) {
    const lane = song.lanes[beats[i]!];
    if (lane) singBeat(lane, beats[i + 1]!, beats[i + 2] === 1, beats[i + 3]!, atSec);
  }
  song.lanes.forEach((lane, i) => {
    lane.score = tick.scores[i] ?? lane.score;
    lane.level = tick.levels[i] ?? 0;
    lane.silent = tick.silent?.includes(i) ?? false;
  });
  screen.tick = tick;
}

export function moveMeters(screen: GameScreen, nowCoreSec: number): void {
  const passedSec = nowCoreSec - screen.metersAtSec;
  screen.song?.lanes.forEach((lane, i) => moveMeter(screen.song!.meters[i]!, lane.level, nowCoreSec, passedSec));
  screen.metersAtSec = nowCoreSec;
}

/** Whether the next frame differs without a new message. If not, draw again only after `receive` or a new size. */
export function isMoving(screen: GameScreen, nowCoreSec: number): boolean {
  if (screen.syncTest) return true;
  const { state } = screen.stage;
  if (state === 'Playing' || state === 'Paused') return true;
  return state === 'Score' && screen.score !== null && nowCoreSec - screen.score.atCoreSec < SCORE_SETTLED_SEC;
}
