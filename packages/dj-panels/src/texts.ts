import type en from '../languages/en.json';

export type TextKey = keyof typeof en;
export type TextArg = string | number;

/** The text in the interface's language with `{0}`, `{1}` … filled in. Reads a signal in the app, so it follows the language. */
export type Translate = (key: TextKey, ...args: TextArg[]) => string;

/** What the app writes above each panel. */
export const TITLES = {
  songbook: 'panel.Songbook',
  sessions: 'panel.Sessions',
} as const satisfies Readonly<Record<string, TextKey>>;

/** What every panel gets from the app. */
export interface Page {
  readonly t: Translate;
  /** Tooltips can be switched off in the app: then this answers undefined. */
  readonly tip: (text: string | undefined) => string | undefined;
  /** A command was refused or failed: tell the user. */
  readonly failed: (error: unknown) => void;
}
