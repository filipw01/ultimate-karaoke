/** Every text goes through a key of `languages/en.json`. The app merges these files with its own and gives its `t`. */
import type { PreviewKey } from '@uk/editor/video-preview';
import type en from '../languages/en.json';

export type TextKey = keyof typeof en;
export type TextArg = string | number;

/** The text in the interface's language with `{0}`, `{1}` … filled in. Reads a signal in the app, so it follows the language. The player of the
 * previews is the editor's, with its texts. */
export type Translate = (key: TextKey | PreviewKey, ...args: TextArg[]) => string;

export interface Page {
  readonly t: Translate;
  /** The interface's language, for numbers, dates and the names of languages. */
  readonly language: string;
}
