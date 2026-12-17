/** Where the playhead is right now: from the core's messages, and at once from what the user just asked for. */
import type { PlaybackMessage } from './audio.ts';

/** What was asked of the core and can't be heard yet. */
interface Asked {
  readonly playing: boolean;
  /** Where it goes; null: where it is. */
  readonly positionMs: number | null;
  readonly sinceMs: number;
  /** The playhead is being dragged: holds until it is let go. */
  readonly held: boolean;
}

export interface Clock {
  readonly asked: Asked | null;
  readonly message: PlaybackMessage | null;
  /** The last one before the newest jump. */
  readonly before: PlaybackMessage | null;
}

export interface Moment {
  readonly playing: boolean;
  readonly playheadMs: number;
}

export const STOPPED: Clock = { asked: null, message: null, before: null };

/** An answer takes as long as the sound buffer. After this time it isn't coming. */
const PATIENCE_MS = 1000;
/** As close as an answer must be to what was asked: a sample, and the clock's rounding. */
const NEAR_MS = 5;

export function heard(clock: Clock, message: PlaybackMessage): Clock {
  const jumped = clock.message && message.jump !== clock.message.jump;
  return { ...clock, message, before: jumped ? clock.message : clock.before };
}

export const ask = (clock: Clock, nowMs: number, asked: { playing: boolean; positionMs?: number; held?: boolean }): Clock =>
  ({ ...clock, asked: { playing: asked.playing, positionMs: asked.positionMs ?? null, sinceMs: nowMs, held: !!asked.held } });

/** The core refused what was asked. */
export const giveUp = (clock: Clock): Clock => ({ ...clock, asked: null });

export function momentAt(clock: Clock, nowMs: number): Moment {
  const { asked } = clock;
  const said = saidAt(clock, nowMs);
  if (!asked || isAnswered(clock, nowMs)) return said;
  return { playing: asked.playing, playheadMs: asked.positionMs ?? said.playheadMs };
}

/** The same as a number that is below zero before the song begins. */
export function exactMs({ message, before }: Clock, nowMs: number): number {
  const holds = before && message && nowMs < message.jumpAtMs ? before : message;
  if (!holds) return 0;
  return holds.playing && holds.positionMs < 0 ? holds.positionMs + (nowMs - holds.atMs) * holds.speed : positionAt(holds, nowMs);
}

/** Without what is answered by now, so it can't come back. */
export const settled = (clock: Clock, nowMs: number): Clock =>
  (clock.asked && isAnswered(clock, nowMs) ? { ...clock, asked: null } : clock);

/** Whether the next frame will look different. */
export function isMoving(clock: Clock, nowMs: number): boolean {
  return momentAt(clock, nowMs).playing || clock.asked !== null || (clock.message !== null && nowMs < clock.message.jumpAtMs);
}

function isAnswered({ asked, message }: Clock, nowMs: number): boolean {
  if (!asked) return true;
  if (asked.held) return false;
  if (nowMs - asked.sinceMs > PATIENCE_MS) return true;
  if (!message || nowMs < message.jumpAtMs || message.playing !== asked.playing) return false;
  return asked.positionMs === null || Math.abs(positionAt(message, message.jumpAtMs) - asked.positionMs) < NEAR_MS;
}

function saidAt({ message, before }: Clock, nowMs: number): Moment {
  const holds = before && message && nowMs < message.jumpAtMs ? before : message;
  return holds ? { playing: holds.playing, playheadMs: positionAt(holds, nowMs) } : { playing: false, playheadMs: 0 };
}

function positionAt({ playing, positionMs, atMs, speed, loop }: PlaybackMessage, nowMs: number): number {
  if (!playing) return positionMs;
  const at = positionMs + (nowMs - atMs) * speed;
  const length = loop ? loop.endMs - loop.startMs : 0;
  if (!loop || length <= 0) return Math.max(0, at);
  // Past the loop's end it goes round, if it was in the loop or before it
  if (at >= loop.endMs && positionMs < loop.endMs) return loop.startMs + (at - loop.endMs) % length;
  // The message is about the next time round, now is still the end of this one
  return Math.max(0, at < loop.startMs && positionMs >= loop.startMs ? at + length : at);
}
