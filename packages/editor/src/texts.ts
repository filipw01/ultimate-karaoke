/** Every text goes through a key of `languages/en.json`. The app merges these files with its own and gives its `t`. */
import type en from '../languages/en.json';
import type { Source } from './audio.ts';

export type TextKey = keyof typeof en;
export type TextArg = string | number;

/** The text in the interface's language with `{0}`, `{1:0.0}` … filled in. Reads a signal in the app, so it follows the language. */
export type Translate = (key: TextKey, ...args: TextArg[]) => string;

/** A text to be shown later: an argument can be a text itself. */
export interface Message {
  readonly key: TextKey;
  readonly args?: readonly (TextArg | Message)[];
}

export const say = (t: Translate, text: string | Message): string =>
  (typeof text === 'string' ? text : t(text.key, ...(text.args ?? []).map(arg => (typeof arg === 'object' ? say(t, arg) : arg))));

export const SOURCE_NAMES: Readonly<Record<Source, TextKey>> = {
  vocals: 'editor.source_vocals', edited: 'editor.source_edited', original: 'editor.source_original',
};
