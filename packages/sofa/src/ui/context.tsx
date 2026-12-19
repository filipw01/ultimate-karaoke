import { Sending } from '../fader.ts';
import type { JSX } from '@solidjs/web';
import { createContext, createEffect, createSignal, useContext } from 'solid-js';
import type { Page } from '../texts.ts';

export const PageContext = createContext<Page>();
export const usePage = (): Page => useContext(PageContext);

/** Runs a command; what goes wrong is told to the user. */
export function useRun(): (command: () => Promise<unknown>) => void {
  const { failed } = usePage();
  return command => void command().catch(failed);
}

export function Sofa(props: { page: Page; children: JSX.Element }) {
  return <PageContext value={props.page}>{props.children}</PageContext>;
}

/** A setting of the core under a fader: what to show, and where to put what the user does. `known`: what the core's view says. */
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
