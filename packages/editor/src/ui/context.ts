import type { Theme } from '@uk/editor-view';
import { createContext, useContext } from 'solid-js';
import type { Session, SessionState } from '../session.ts';
import type { Translate } from '../texts.ts';

/** What every part of the open editor needs. */
export interface EditorContext {
  readonly session: Session;
  readonly state: () => SessionState;
  readonly t: Translate;
  readonly theme: () => Theme;
  /** Cmd and ⌥ in the key names. */
  readonly mac: boolean;
  /** Saves and tells the app; asks first if saving fails. */
  readonly leave: () => void;
  /** Runs after each drawing of the canvas, for what moves with the playhead. Returns the function that ends it. */
  readonly onFrame: (listener: () => void) => () => void;
  /** The keyboard goes back to the canvas. */
  readonly focusCanvas: () => void;
}

export const Context = createContext<EditorContext>();
export const useEditor = (): EditorContext => useContext(Context);
