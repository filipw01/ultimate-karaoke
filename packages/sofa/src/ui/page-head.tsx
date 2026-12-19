import type { JSX } from '@solidjs/web';
import { createContext, useContext } from 'solid-js';
import type { SettingsPage } from '../settings-host.ts';
import { usePage } from './context.tsx';
import { Button } from './parts.tsx';

/** What a page can ask of the window around it. */
export interface Window {
  close(): void;
  open(page: SettingsPage): void;
}
export const WindowContext = createContext<Window>();

/** The page's name, one line about it, its buttons, and Close. */
export function PageHead(props: { title: string; description?: string; children?: JSX.Element }) {
  const { t } = usePage();
  const settings = useWindow();
  return (
    <header class="uks-head">
      <h3>{props.title}</h3>
      <span class="uks-description">{props.description}</span>
      {props.children}
      <Button kind="white" onClick={() => settings.close()}>{t('settings.close')}</Button>
    </header>
  );
}

export const useWindow = (): Window => useContext(WindowContext);
