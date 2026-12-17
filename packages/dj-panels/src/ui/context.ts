import { createContext, createEffect, createSignal, useContext } from 'solid-js';
import { Sending } from '../fader.ts';
import { Frames } from '../meter.ts';
import type { Page } from '../texts.ts';

export const PageContext = createContext<Page>();
export const usePage = (): Page => useContext(PageContext);

/** All meters of the page share one frame callback. */
export const frames = new Frames(frame => void requestAnimationFrame(frame));

/** A setting of the core under a fader: what to show, and where to put what the DJ does. `known`: what the core's view says. */
export function createSetting(known: () => number, send: (value: number) => Promise<void>): { readonly value: () => number; readonly set: (value: number) => void } {
  const { failed } = usePage();
  const [version, setVersion] = createSignal(0);
  const sending = new Sending<number>(send, () => setVersion(n => n + 1), failed);
  createEffect(known, () => sending.viewChanged());
  return {
    value: () => {
      version();
      return sending.shown(known());
    },
    set: value => sending.set(value),
  };
}

/** Runs a command; what goes wrong is told to the DJ. */
export function useRun(): (command: () => Promise<unknown>) => void {
  const { failed } = usePage();
  return command => void command().catch(failed);
}
