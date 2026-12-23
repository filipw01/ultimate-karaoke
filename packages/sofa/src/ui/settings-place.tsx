import { Making } from './making.tsx';
import { Online } from './online.tsx';
import { Language, Shortcuts, Log } from './system.tsx';
import type { RoomPanels } from '../settings-host.ts';
import { Game, Video, Songs, Phones } from './room.tsx';
/** Settings as a place (docs/ui, rules 4 and 5): its pages are listed on the left, the chosen one fills the rest. */
import { For, Match, Switch, createEffect } from 'solid-js';
import { PAGE_NAMES } from '../names.ts';
import { PAGES } from '../settings-host.ts';
import type { MicrophonesHost, MicrophonesView, SettingsPage, SoundHost, SoundView } from '../settings-host.ts';
import type { Page } from '../texts.ts';
import { moveByArrows } from './arrows.ts';
import { Sofa, usePage } from './context.tsx';
import { Microphones } from './microphones.tsx';
import { fades } from './fades.ts';
import { SettingsContext } from './page-head.tsx';
import { Sound } from './sound.tsx';

export interface SettingsPlaceProps extends RoomPanels {
  readonly page: Page;
  readonly microphones: { readonly view: MicrophonesView; readonly host: MicrophonesHost };
  readonly sound: { readonly view: SoundView; readonly host: SoundHost };
  readonly shown: SettingsPage;
  readonly show: (page: SettingsPage) => void;
}

export function SettingsPlace(props: SettingsPlaceProps) {
  return (
    <Sofa page={props.page}>
      <Frame {...props} />
    </Sofa>
  );
}

function Frame(props: SettingsPlaceProps) {
  const { t } = usePage();
  const shown = () => props.shown;
  let box!: HTMLElement;
  // The ring stays on the page that is shown when another opens from elsewhere (a key, a link in a pane)
  createEffect(shown, () => {
    if (!document.activeElement?.closest('.uks-settings nav')) return;
    box.querySelector<HTMLElement>('nav [aria-current="page"]')?.focus({ preventScroll: true });
  });

  return (
    <SettingsContext value={{ open: page => props.show(page) }}>
      <section class="uks-settings" aria-label={t('settings.title')} ref={el => (box = el)} onKeyDown={event => {
        if (!(event.target as HTMLElement).closest('dialog')) moveByArrows(event, box);
      }}>
        <nav aria-label={t('settings.title')}>
          <For each={PAGES}>
            {page => (
              <button type="button" data-first={shown() === page ? '' : undefined} aria-current={shown() === page ? 'page' : undefined} onClick={() => props.show(page)}>{t(PAGE_NAMES[page])}</button>
            )}
          </For>
        </nav>
        {/* The list of shortcuts has nothing to press: the pane itself takes the focus there, and the arrows scroll it */}
        <div class={['uks-pane', { dense: shown() === 'microphones' || shown() === 'sound' }]} tabindex={shown() === 'shortcuts' ? 0 : undefined} data-scrolls={shown() === 'shortcuts' ? '' : undefined} ref={fades}>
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
        </div>
      </section>
    </SettingsContext>
  );
}
