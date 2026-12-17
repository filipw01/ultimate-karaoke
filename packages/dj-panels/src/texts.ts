/** Ultrastar DJ's keys and translations, as they are. The app has nearly all of them already and gives its own `t`. */
import type en from '../languages/en.json';

export type TextKey = keyof typeof en;
export type TextArg = string | number;

/** The text in the interface's language with `{0}`, `{1}` … filled in. Reads a signal in the app, so it follows the language. */
export type Translate = (key: TextKey, ...args: TextArg[]) => string;

/** What the app writes above each panel. */
export const TITLES = {
  audioOutput: 'window.audio_output',
  audioInput: 'window.audio_input_players_microphones',
  gamePlayer: 'window.game_player_transport_song',
  gameDisplays: 'window.game_displays',
  songbook: 'panel.Songbook',
  sessions: 'panel.Sessions',
} as const satisfies Readonly<Record<string, TextKey>>;

/** What every panel gets from the app. */
export interface Page {
  readonly t: Translate;
  /** Tooltips can be switched off in the app: then this answers undefined. */
  readonly tip: (text: string | undefined) => string | undefined;
  /** A command was refused or failed: tell the DJ. */
  readonly failed: (error: unknown) => void;
}
