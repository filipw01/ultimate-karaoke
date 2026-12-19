import type { OutputOption, ChosenOutput } from './audio-host.ts';

/** The chosen one is in the list even while it is not there to choose: unplugged, or the list could not be read. */
export function outputChoices(options: readonly OutputOption[], chosen: ChosenOutput): { readonly value: string; readonly label: string }[] {
  const choices = options.map(({ key, label }) => ({ value: key, label }));
  return choices.some(({ value }) => value === chosen.key) ? choices : [...choices, { value: chosen.key, label: chosen.name }];
}
