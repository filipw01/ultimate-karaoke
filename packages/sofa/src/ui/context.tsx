import type { JSX } from '@solidjs/web';
import { createContext, useContext } from 'solid-js';
import { PageContext as PanelContext } from '@uk/dj-panels/src/ui/context.ts';
import type { Page as PanelPage } from '@uk/dj-panels';
import type { Page } from '../texts.ts';

const SofaContext = createContext<Page>();
export const usePage = (): Page => useContext(SofaContext);

/** The page for sofa's parts, and for those taken from dj-panels (the dropdown, the sending of a value), which use no texts of their own. */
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
