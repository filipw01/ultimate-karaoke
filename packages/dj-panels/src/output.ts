/** What the cards of the Audio Output panel say. */
import type { AudioOutputView, ChosenOutput, OutputOption } from './audio-host.ts';
import type { FaderRange } from './fader.ts';
import type { TextKey } from './texts.ts';

/** How much later the game's speakers play. */
export const LATENCY: FaderRange = { min: 0, max: 800, reset: 0, step: 5 };

/** As `uk_media::MediaState`. */
export type MediaState = 'Idle' | 'Loading' | 'Ready' | 'Playing' | 'Paused' | 'Buffering' | 'Ended' | 'Error';

/** Nothing is said about a channel that is empty. */
export const MEDIA_STATES: Readonly<Record<MediaState, TextKey | null>> = {
  Idle: null,
  Loading: 'media_state.Loading',
  Ready: 'media_state.Ready',
  Playing: 'media_state.Playing',
  Paused: 'media_state.Paused',
  Buffering: 'media_state.Buffering',
  Ended: 'media_state.Ended',
  Error: 'media_state.Error',
};

/** The chosen one is in the list even while it is not there to choose: unplugged, or the list could not be read. */
export function outputChoices(options: readonly OutputOption[], chosen: ChosenOutput): { readonly value: string; readonly label: string }[] {
  const choices = options.map(({ key, label }) => ({ value: key, label }));
  return choices.some(({ value }) => value === chosen.key) ? choices : [...choices, { value: chosen.key, label: chosen.name }];
}

/**
 * What the list shows: what is heard while another output stands in, so that the chosen one can be chosen again when it is back. While
 * nothing is heard, the chosen one, "not connected".
 */
export const shownKey = ({ key, playingKey, note }: ChosenOutput): string => (note !== null && playingKey ? playingKey : key);

/** "System default" has the key "auto|0"; no speaker of its own was found. */
export const isOnlySystem = ({ options }: AudioOutputView): boolean => options.every(({ key }) => key.startsWith('auto|'));
