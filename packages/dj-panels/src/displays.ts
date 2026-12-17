/** What the Game Displays panel says. */
import type { DisplayView, DisplaysView, SingleScreenMode } from './displays-host.ts';
import type { TextKey } from './texts.ts';

export const MODE_NAMES: Readonly<Record<SingleScreenMode, TextKey>> = { Automatic: 'single.mode_Automatic', On: 'single.mode_On', Off: 'single.mode_Off' };

export const numberOf = ({ id }: DisplayView): number => (id === 'Beamer1' ? 1 : 2);

/** The mode was changed, or a screen came or went, while a song runs. */
export function waitsForSongEnd({ singleScreenMode, screenCount, isSingleScreen }: DisplaysView): boolean {
  const wanted = singleScreenMode === 'On' || (singleScreenMode === 'Automatic' && screenCount <= 1);
  return wanted !== isSingleScreen;
}

/**
 * - `own`: opened and closed here.
 * - `automatic`: in single-screen mode the first one opens by itself for each song.
 * - `unused`: and the second cannot be opened; its players are shown on the first.
 */
export const useOf = (display: DisplayView, { isSingleScreen }: DisplaysView): 'own' | 'automatic' | 'unused' =>
  (!isSingleScreen ? 'own' : display.id === 'Beamer1' ? 'automatic' : 'unused');

export const stateOf = ({ isOpen, isFullscreen }: DisplayView): TextKey => (!isOpen ? 'state.closed' : isFullscreen ? 'state.fullscreen' : 'state.open');
