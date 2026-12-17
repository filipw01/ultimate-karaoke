/** Where the preview is. */
import type { DjMicView } from './audio-host.ts';
import { clockText } from './player.ts';
import type { Times } from './player.ts';
import type { PreviewView } from './preview-host.ts';
import type { TextKey } from './texts.ts';

/** null: no song, or its length is not known. */
export function previewTimes({ song, isPlaying, atCoreSec, positionSec, lengthSec }: PreviewView, nowSec: number): Times | null {
  if (!song || lengthSec <= 0) return null;
  const now = Math.min(lengthSec, Math.max(0, isPlaying ? positionSec + Math.max(0, nowSec - atCoreSec) : positionSec));
  return { elapsed: clockText(now), remaining: clockText(lengthSec - now), fraction: now / lengthSec };
}

/** What the switch under the preview does, or why it does nothing. */
export function djMicSwitchTip({ connecting, on, canTurnOn }: DjMicView): TextKey {
  if (connecting) return 'dj_mic.connecting';
  if (!on && !canTurnOn) return 'dj_mic.off_during_song';
  return on ? 'dj_mic.switch_off_tip' : 'dj_mic.switch_on_tip';
}
