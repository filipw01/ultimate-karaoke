import type { Theme } from '@uk/editor-view';
import { createContext, useContext } from 'solid-js';
import type { Direction, VideoPreviewHost } from '../host.ts';
import type { Session, SessionState } from '../session.ts';
import type { Translate } from '../texts.ts';

/** What every part of the open editor needs. */
export interface EditorContext {
  readonly session: Session;
  readonly state: () => SessionState;
  readonly t: Translate;
  readonly theme: () => Theme;
  /** The interface's language, for dates and the names of languages. */
  readonly locale: () => string;
  /** Cmd and ⌥ in the key names. */
  readonly mac: boolean;
  /** Saves and tells the app: to the library, or to another song. Asks first if saving fails. */
  readonly leave: (to?: Direction) => void;
  /** null: the app has no songs before and after this one. */
  readonly neighbours: () => { readonly [D in Direction]: boolean } | null;
  /** null: the app can't. */
  readonly processAgain: (() => void) | null;
  /** null: the app can't. */
  readonly videoPreview: VideoPreviewHost | null;
  /** Where the song's own video is; none: the app has none to show. */
  readonly songVideo: () => readonly string[];
  /** Runs after each drawing of the canvas, for what moves with the playhead. Returns the function that ends it. */
  readonly onFrame: (listener: () => void) => () => void;
  /** The keyboard goes back to the canvas. */
  readonly focusCanvas: () => void;
}

export const Context = createContext<EditorContext>();
export const useEditor = (): EditorContext => useContext(Context);
