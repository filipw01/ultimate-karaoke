/**
 * The MIX knob: how loud a microphone is on the speakers, nothing else. As `uk_core::players::mix_scale`: up to 100 % it is linear over the
 * first 60 % of its way; above, it makes the voice louder in dB, for microphones whose gain is turned far down. It snaps to 100 %.
 */
import type { QuietMicHint } from './audio-host.ts';
import type { FaderRange } from './fader.ts';
import type { TextKey } from './texts.ts';

export const MAX_DB = 30;
/** Where the knob is at 100 %. */
export const UNITY_KNOB = 0.6;
const SNAP_RANGE = 0.015;

/** A double click goes back to a new player's 80 %. */
export const MIX_KNOB: FaderRange = { min: 0, max: 1, reset: 0.8 * UNITY_KNOB, step: 0.001 };

/** The factor for a place of the knob: whole per cent up to 100 %, half dB above. */
export function mixOfKnob(knob: number): number {
  if (Math.abs(knob - UNITY_KNOB) <= SNAP_RANGE) return 1;
  if (knob < UNITY_KNOB) return Math.round((Math.max(0, knob) / UNITY_KNOB) * 100) / 100;
  const db = ((Math.min(1, knob) - UNITY_KNOB) / (1 - UNITY_KNOB)) * MAX_DB;
  return 10 ** (Math.round(db * 2) / 2 / 20);
}

export const knobOfMix = (mix: number): number =>
  (mix <= 1 ? Math.max(0, mix) * UNITY_KNOB : Math.min(1, UNITY_KNOB + ((20 * Math.log10(mix)) / MAX_DB) * (1 - UNITY_KNOB)));

/** "80 %", above 100 % "+12 dB". */
export const mixText = (mix: number): string => (mix <= 1 ? `${Math.round(mix * 100)} %` : `+${Math.round(20 * Math.log10(mix))} dB`);

/** The game hears this microphone, but nobody else does: which knob to raise. */
export const quietText = (hint: QuietMicHint | undefined): TextKey | null =>
  (hint === 'RaiseMix' ? 'audio_input.too_quiet_mix' : hint === 'RaiseGain' ? 'audio_input.too_quiet_gain' : null);
