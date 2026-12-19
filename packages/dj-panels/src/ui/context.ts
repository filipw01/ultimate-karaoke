import { createContext, useContext } from 'solid-js';
import type { Page } from '../texts.ts';

export const PageContext = createContext<Page>();
export const usePage = (): Page => useContext(PageContext);

/** Runs a command; what goes wrong is told to the user. */
export function useRun(): (command: () => Promise<unknown>) => void {
  const { failed } = usePage();
  return command => void command().catch(failed);
}
