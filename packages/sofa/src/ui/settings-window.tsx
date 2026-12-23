import { Making } from './making.tsx';
import { Online } from './online.tsx';
import { Language, Shortcuts, Log } from './system.tsx';
import type { RoomPanels } from '../settings-host.ts';
import { Game, Video, Songs, Phones } from './room.tsx';
/** The settings window (docs/ui rules 4 and 5): almost the whole screen over a dimmed ground, its pages listed on the left. Esc or Close closes it. */
import { For, Match, Switch, createEffect, createSignal, onSettled, untrack } from 'solid-js';
import { PAGE_NAMES } from '../names.ts';
import { PAGES } from '../settings-host.ts';
import type { MicrophonesHost, MicrophonesView, SettingsPage, SettingsWindowHost, SoundHost, SoundView } from '../settings-host.ts';
import type { Page } from '../texts.ts';
import { Sofa, usePage } from './context.tsx';
import { Microphones } from './microphones.tsx';
import { WindowContext } from './page-head.tsx';
import type { Window } from './page-head.tsx';
import { Sound } from './sound.tsx';

export interface SettingsWindowProps extends RoomPanels {
  readonly page: Page;
  readonly host: SettingsWindowHost;
  readonly microphones: { readonly view: MicrophonesView; readonly host: MicrophonesHost };
  readonly sound: { readonly view: SoundView; readonly host: SoundHost };
  /** The page it opens on. */
  readonly start?: SettingsPage;
}

export function SettingsWindow(props: SettingsWindowProps) {
  return (
    <Sofa page={props.page}>
      <Frame {...props} />
    </Sofa>
  );
}

function Frame(props: SettingsWindowProps) {
  const { t } = usePage();
  const [shown, show] = createSignal<SettingsPage>(untrack(() => props.start) ?? 'microphones');
  const settings: Window = { close: () => props.host.close(), open: page => show(page) };
  let box!: HTMLDivElement;
  onSettled(() => {
    // Whoever just chose the place in the row stays there
    if (document.activeElement === document.body) box.querySelector<HTMLElement>('nav [aria-current="page"]')?.focus({ preventScroll: true });
    // What has a use for Escape (an open list, a name being typed) keeps it from here
    const keys = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || event.defaultPrevented) return;
      event.preventDefault();
      props.host.close();
    };
    window.addEventListener('keydown', keys);
    return () => window.removeEventListener('keydown', keys);
  });
  // The ring stays on the page that is shown when another opens from elsewhere (a key, a link in a pane)
  createEffect(shown, () => {
    if (!document.activeElement?.closest('.uks-window nav')) return;
    box.querySelector<HTMLElement>('nav [aria-current="page"]')?.focus({ preventScroll: true });
  });

  return (
    <WindowContext value={settings}>
      <div class="uks-ground">
        <div class="uks-window" role="dialog" aria-modal="true" aria-label={t('settings.title')} ref={el => (box = el)}>
          <nav aria-label={t('settings.title')}>
            <h2>{t('settings.title')}</h2>
            <For each={PAGES}>
              {page => (
                <button type="button" aria-current={shown() === page ? 'page' : undefined} onClick={() => show(page)}>{t(PAGE_NAMES[page])}</button>
              )}
            </For>
          </nav>
          <main class="uks-pane">
            <Switch>
              <Match when={shown() === 'microphones'}><Microphones view={props.microphones.view} host={props.microphones.host} /></Match>
              <Match when={shown() === 'sound'}><Sound view={props.sound.view} host={props.sound.host} /></Match>
              <Match when={shown() === 'game'}><Game view={props.game.view} host={props.game.host} /></Match>
              <Match when={shown() === 'video'}><Video view={props.video.view} host={props.video.host} /></Match>
              <Match when={shown() === 'songs'}><Songs view={props.songs.view} host={props.songs.host} /></Match>
              <Match when={shown() === 'phones'}><Phones view={props.phones.view} host={props.phones.host} /></Match>
              <Match when={shown() === 'making'}><Making {...props.making} /></Match>
              <Match when={shown() === 'online'}><Online {...props.online} /></Match>
              <Match when={shown() === 'language'}><Language {...props.language} /></Match>
              <Match when={shown() === 'shortcuts'}><Shortcuts {...props.shortcuts} /></Match>
              <Match when={shown() === 'log'}><Log {...props.log} /></Match>
            </Switch>
          </main>
        </div>
      </div>
    </WindowContext>
  );
}
