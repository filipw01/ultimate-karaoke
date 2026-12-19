/** The settings' keys. The app has its own `t` over the root `languages/`; these keys are added there. */
import type en from '../languages/en.json';

export type TextKey = keyof typeof en;
export type TextArg = string | number;

/** The text in the interface's language with `{0}`, `{1}` … filled in. Reads a signal in the app, so it follows the language. */
export type Translate = (key: TextKey, ...args: TextArg[]) => string;

/** What the window gets from the app. */
export interface Page {
  readonly t: Translate;
  /** Tooltips can be switched off in the app: then this answers undefined. */
  readonly tip: (text: string | undefined) => string | undefined;
  /** A command was refused or failed: tell the room. */
  readonly failed: (error: unknown) => void;
}

export const TITLES = { sessions: 'panel.Sessions' } as const satisfies Record<string, TextKey>;
