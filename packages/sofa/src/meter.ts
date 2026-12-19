/** Level meters: where a level is on the scale, and the line that holds the loudest moment. As `uk_core::playback::meter_scale` and Ultrastar
 * DJ's MeterFader. */

/** In dB. Yellow from `warnDb`, red from `clipDb`. */
export interface MeterScale {
  readonly minDb: number;
  readonly maxDb: number;
  readonly warnDb: number;
  readonly clipDb: number;
}

/** Every meter is yellow from 80 % and red from 90 % of its range, so they look alike. */
export const MUSIC: MeterScale = { minDb: -40, maxDb: 0, warnDb: -8, clipDb: -4 };
export const MICROPHONE: MeterScale = { minDb: -70, maxDb: 0, warnDb: -14, clipDb: -7 };

export const fractionOfDb = ({ minDb, maxDb }: MeterScale, db: number): number =>
  (maxDb <= minDb ? 0 : Math.min(1, Math.max(0, (db - minDb) / (maxDb - minDb))));

/** `amplitude`: 1 is full scale. */
export const fractionOf = (scale: MeterScale, amplitude: number): number => (amplitude > 0 ? fractionOfDb(scale, 20 * Math.log10(amplitude)) : 0);
