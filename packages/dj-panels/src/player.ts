/** What the Game Player card shows and where it is. */
import type { GamePlayerView, LyricsHiding, Place, StagePosition, StageSinger, StageSong } from './player-host.ts';
import type { TextKey, Translate } from './texts.ts';
import type { FaderRange } from './fader.ts';

export const VOLUME: FaderRange = { min: 0, max: 1, reset: 0.8, step: 0.01 };
export const TRACK: FaderRange = { min: 0, max: 1, reset: 1, step: 0.01 };

/** Slower, to practise. */
export const SPEEDS: readonly number[] = [1, 0.9, 0.8, 0.7];

/** "1×", "0.75×". */
export const speedText = (speed: number): string => `${Number(speed.toFixed(2))}×`;

export const HIDING_NAMES: Readonly<Record<LyricsHiding, TextKey>> = {
  None: 'dj.hide_lyrics_0',
  LastWord: 'dj.hide_lyrics_1',
  EveryThirdWord: 'dj.hide_lyrics_2',
  EveryOtherWord: 'dj.hide_lyrics_3',
  AllButFirstWord: 'dj.hide_lyrics_4',
  All: 'dj.hide_lyrics_5',
};

// ──── Time ────

export interface Times {
  readonly elapsed: string;
  readonly remaining: string;
  /** 0 to 1. */
  readonly fraction: number;
}

export const clockText = (sec: number): string => `${Math.floor(sec / 60)}:${String(Math.floor(sec) % 60).padStart(2, '0')}`;

/** The song's clock at a moment of the core's. */
export const clockAt = ({ atCoreSec, clockSec, running }: StagePosition, speed: number, nowSec: number): number =>
  (running ? clockSec + Math.max(0, nowSec - atCoreSec) * speed : clockSec);

/** As `uk_core::timing::SongTimeline`. */
export function timesAt(position: StagePosition, speed: number, nowSec: number): Times {
  const { startSec, endSec } = position.timeline;
  const length = Math.max(0, endSec - startSec);
  const inSong = (sec: number) => Math.min(length, Math.max(0, sec));
  const clock = clockAt(position, speed, nowSec);
  const elapsed = inSong(clock - startSec);
  return { elapsed: clockText(elapsed), remaining: clockText(inSong(endSec - clock)), fraction: length > 0 ? elapsed / length : 0 };
}

/** As `playback_rules::MIN_SKIP_SEC`: less is a slip on the progress line. */
const MIN_SKIP_SEC = 1;

/** The song's clock at a place of the progress line; null: that is behind it, or nearly where it is. */
export function skipTarget(position: StagePosition, speed: number, nowSec: number, fraction: number): number | null {
  const { startSec, endSec } = position.timeline;
  const target = startSec + fraction * (endSec - startSec);
  return target - clockAt(position, speed, nowSec) >= MIN_SKIP_SEC ? target : null;
}

// ──── Singers ────

/** "Bradley Cooper" from the file, else "Voice 1"; or "Both voices". */
export function voiceText(t: Translate, { voice }: StageSinger, song: StageSong | null): string {
  if (voice === null) return '';
  if (voice === -1) return t('game_player.both_voices');
  return (voice === 0 ? song?.voice1 : song?.voice2) || t('game_player.voice_n', voice + 1);
}

// ──── Buttons ────

export function playTip({ state, playButton }: GamePlayerView): TextKey {
  if (playButton === 'Pause') return 'game_player.pause';
  if (playButton === 'Resume') return 'game_player.resume';
  return state === 'Countdown' ? 'game_player.starting' : state === 'Score' ? 'game_player.play_again' : 'game_player.play';
}

/**
 * Without a display there is one clear button instead of dead ones. On one screen the display is in front only during a song: then there is
 * no start view to go to, and Stop only while there is something to stop.
 */
export function buttonsOf({ anyDisplayOpen, isSingleScreen, canStop, song }: GamePlayerView) {
  return {
    selectDisplays: !anyDisplayOpen,
    homeAndReady: anyDisplayOpen && !isSingleScreen,
    play: anyDisplayOpen,
    stopAndSkip: anyDisplayOpen && (!isSingleScreen || canStop),
    speed: anyDisplayOpen && song !== null,
  };
}

// ──── Where the card is ────

export interface Size {
  readonly width: number;
  readonly height: number;
}

const EDGE = 16;

/** Never out of reach: the window can have become smaller, the card larger. */
export const insideWindow = ({ x, y }: Place, card: Size, window: Size): Place => ({
  x: Math.min(Math.max(0, x), Math.max(0, window.width - card.width)),
  y: Math.min(Math.max(0, y), Math.max(0, window.height - card.height)),
});

/** At the top, left of the panel with the preview and the queue. */
export const firstPlace = (card: Size, window: Size, rightPanelWidth: number): Place => ({ x: Math.max(0, window.width - rightPanelWidth - card.width - EDGE), y: EDGE });
