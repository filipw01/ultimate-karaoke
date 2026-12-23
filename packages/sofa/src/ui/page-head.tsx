import type { JSX } from '@solidjs/web';
import { createContext, useContext } from 'solid-js';
import type { SettingsPage } from '../settings-host.ts';

/** What a page can ask of the place around it. */
export interface SettingsFrame {
  open(page: SettingsPage): void;
}
export const SettingsContext = createContext<SettingsFrame>();

/** The page's name, one line about it, and its buttons. */
export function PageHead(props: { title: string; description?: string; children?: JSX.Element }) {
  return (
    <header class="uks-head">
      <h3>{props.title}</h3>
      <span class="uks-description">{props.description}</span>
      {props.children}
    </header>
  );
}

export const useSettings = (): SettingsFrame => useContext(SettingsContext);
