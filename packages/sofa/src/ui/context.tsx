import { Sending } from '../fader.ts';
import type { JSX } from '@solidjs/web';
import { createContext, createEffect, createSignal, useContext } from 'solid-js';
import { PageContext as PanelContext } from '@uk/dj-panels/src/ui/context.ts';
import type { Page as PanelPage } from '@uk/dj-panels';
import type { Page } from '../texts.ts';

const SofaContext = createContext<Page>();
export const usePage = (): Page => useContext(SofaContext);

/** The page for sofa's parts, and for those taken from dj-panels (the dropdown), which use no texts of their own. */
export function Sofa(props: { page: Page; children: JSX.Element }) {
  const panel: PanelPage = {
    t: key => key,
    tip: text => props.page.tip(text),
    failed: error => props.page.failed(error),
  };
  return (
    <SofaContext value={props.page}>
      <PanelContext value={panel}>{props.children}</PanelContext>
    </SofaContext>
  );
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
