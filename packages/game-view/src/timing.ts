/** Beats, seconds and the texts of times. `bpm` is the chart's value: four beats per beat of the music. */
import type { SongTimeline } from './core.ts';
import type { TickMessage } from './messages.ts';

const clamp = (value: number, min: number, max: number): number => Math.min(max, Math.max(min, value));

export const beatLengthSec = (bpm: number): number => 60 / (bpm * 4);
export const beatAt = (sec: number, bpm: number, gapMs: number): number => (sec - gapMs / 1000) / beatLengthSec(bpm);
export const secondsAt = (beat: number, bpm: number, gapMs: number): number => beat * beatLengthSec(bpm) + gapMs / 1000;
export const msToBeats = (bpm: number, ms: number): number => (ms / 1000) * (bpm / 60) * 4;

export const lengthSec = (line: SongTimeline): number => Math.max(0, line.endSec - line.startSec);
export const elapsedSec = (line: SongTimeline, clockSec: number): number => clamp(clockSec - line.startSec, 0, lengthSec(line));
export const remainingSec = (line: SongTimeline, clockSec: number): number => clamp(line.endSec - clockSec, 0, lengthSec(line));
export const playedShare = (line: SongTimeline, clockSec: number): number =>
  lengthSec(line) > 0 ? elapsedSec(line, clockSec) / lengthSec(line) : 0;

/** The view moves on by itself between two ticks, but not for longer than this: then the core hangs. */
export const MAX_AHEAD_SEC = 0.5;

/** How far the song went on since the tick. */
export const aheadSec = (tick: TickMessage, nowCoreSec: number): number =>
  tick.running ? clamp(nowCoreSec - tick.atCoreSec, 0, MAX_AHEAD_SEC) * tick.speed : 0;

const SYNC_PERIOD_SEC = 1;
const SYNC_FLASH_SEC = 0.1;

/** `latency_model::sync_flash_on`: the flash is on when the audience hears the click. */
export function syncFlashOn(secSinceFirstClick: number, latencyMs: number): boolean {
  const heardSec = secSinceFirstClick - latencyMs / 1000;
  return heardSec >= 0 && heardSec % SYNC_PERIOD_SEC < SYNC_FLASH_SEC;
}

/** "3:07". */
export function clockText(seconds: number): string {
  const whole = Math.floor(seconds);
  return `${Math.floor(whole / 60)}:${`${whole % 60}`.padStart(2, '0')}`;
}

/** "0.75×". */
export const speedText = (speed: number): string => `${Number(speed.toFixed(2))}×`;
export const isSlowedOrFast = (speed: number): boolean => Math.abs(speed - 1) > 0.001;
