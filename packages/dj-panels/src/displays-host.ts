/**
 * The singers' displays, as the Game Displays panel needs them. The windows are the app's (`apps/desktop/src-tauri`), the rules are in
 * `uk_core::displays`. The app remembers by itself on which screen and where each window was; the panel only says where it is now.
 */
import type { PlayerView } from './audio-host.ts';

/** As `uk_core::displays::DisplayId`. */
export type DisplayId = 'Beamer1' | 'Beamer2';

/** As `uk_core::displays::SingleScreenMode`. Automatic: on while only one screen is connected. */
export type SingleScreenMode = 'Automatic' | 'On' | 'Off';
export const SINGLE_SCREEN_MODES: readonly SingleScreenMode[] = ['Automatic', 'On', 'Off'];

export interface DisplaysView {
  /** Higher is newer. */
  readonly revision: number;
  readonly screenCount: number;
  readonly singleScreenMode: SingleScreenMode;
  /** The game fills the DJ's window for each song. Changes only after a song, so it can differ from what the mode asks for. */
  readonly isSingleScreen: boolean;
  /** Both, the first first. */
  readonly displays: readonly DisplayView[];
}

export interface DisplayView {
  readonly id: DisplayId;
  readonly isOpen: boolean;
  readonly isFullscreen: boolean;
  /** "BenQ MX525 · 1920×1080", with "same screen as Ultrastar DJ" if so (`screen.same_as_dj`). null while it is closed. */
  readonly screen: string | null;
  /** As assigned, also in single-screen mode. Nobody is on both. */
  readonly playerIds: readonly number[];
}

/** The hint after a song that this computer could not draw smoothly (`struggled` of `@uk/game-view`), with the switch of Settings. */
export interface EffectsHint {
  /** Any display, during the last song. */
  readonly stuttered: boolean;
  /** "Reduce effects" is on. */
  readonly reduced: boolean;
  setReduced(reduced: boolean): Promise<void>;
}

/** Who can sing on a display: from the `AudioView`. */
export type DisplayPlayer = Pick<PlayerView, 'id' | 'name' | 'color' | 'mic'>;

export interface DisplaysHost {
  setSingleScreenMode(mode: SingleScreenMode): Promise<void>;
  /** Where it was the last time if that screen is there, else next to the DJ's window. */
  openDisplay(id: DisplayId): Promise<void>;
  closeDisplay(id: DisplayId): Promise<void>;
  /** On the screen it is on. */
  setFullscreen(id: DisplayId, fullscreen: boolean): Promise<void>;
  /** They leave the other display. null: on none. */
  assignPlayer(playerId: number, display: DisplayId | null): Promise<void>;
}
