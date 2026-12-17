import { For, Show, createSignal } from 'solid-js';
import { SINGLE_SCREEN_MODES } from '../displays-host.ts';
import type { DisplayPlayer, DisplayView, DisplaysHost, DisplaysView, EffectsHint, SingleScreenMode } from '../displays-host.ts';
import { MODE_NAMES, numberOf, stateOf, useOf, waitsForSongEnd } from '../displays.ts';
import type { Page } from '../texts.ts';
import { PageContext, usePage, useRun } from './context.ts';
import { Dropdown, IconButton, StartStop, Switch } from './controls.tsx';
import { Dialog } from './dialog.tsx';
import { Icon } from './icon.tsx';
import { ScreensPicture } from './screens-picture.tsx';

export interface GameDisplaysProps {
  readonly page: Page;
  readonly view: DisplaysView;
  /** All of them; one without a microphone cannot be put on a display. */
  readonly players: readonly DisplayPlayer[];
  readonly host: DisplaysHost;
  /** Left out: no hint. */
  readonly effects?: EffectsHint | undefined;
}

/** Where the singers see their notes: one screen for all, or one or two displays, and who sings on which. */
export function GameDisplays(props: GameDisplaysProps) {
  return (
    <PageContext value={props.page}>
      <Panel {...props} />
    </PageContext>
  );
}

function Panel(props: GameDisplaysProps) {
  const { t } = usePage();
  return (
    <div class="ukd-panel">
      <Show when={props.effects?.stuttered}><Stuttered effects={props.effects!} /></Show>
      <SingleScreen view={props.view} host={props.host} />
      <For each={props.view.displays} keyed={display => display.id}>
        {display => <Display display={display()} view={props.view} players={props.players} host={props.host} />}
      </For>
      <p class="muted small">{t('displays.players_need_microphone_audio')}</p>
    </div>
  );
}

/** Stays when it is switched on: until a song ran smoothly. */
function Stuttered(props: { effects: EffectsHint }) {
  const { t } = usePage();
  const run = useRun();
  return (
    <section class="card ukd-stuttered" role="status">
      <h3 class="title">{t('effects_hint.title')}</h3>
      <div class="setting">
        <div>
          <p>{t('settings.reduce_effects')}</p>
          <p class="muted small">{t('settings.reduce_effects_hint')}</p>
        </div>
        <Switch name={t('settings.reduce_effects')} on={props.effects.reduced} change={on => run(() => props.effects.setReduced(on))} />
      </div>
    </section>
  );
}

function SingleScreen(props: { view: DisplaysView; host: DisplaysHost }) {
  const { t } = usePage();
  const run = useRun();
  const [explained, setExplained] = createSignal(false);
  const screens = () => (props.view.screenCount === 1 ? t('single.one_screen') : t('single.screens', props.view.screenCount));
  return (
    <section class="card ukd-single">
      <div class="ukd-head">
        <h3 class="title">{t('single.title')}</h3>
        <IconButton icon="info" name={t('single.info_tip')} class="ukd-info" onClick={() => setExplained(true)} />
        <span class={['ukd-pill', { single: props.view.isSingleScreen }]}>{t(props.view.isSingleScreen ? 'single.active' : 'single.inactive')}</span>
      </div>
      <Dropdown
        name={t('single.title')} options={SINGLE_SCREEN_MODES.map(value => ({ value, label: t(MODE_NAMES[value]) }))} value={props.view.singleScreenMode}
        change={mode => run(() => props.host.setSingleScreenMode(mode as SingleScreenMode))}
      />
      <p class="muted small">{waitsForSongEnd(props.view) ? `${screens()} — ${t('single.after_song')}` : screens()}</p>
      <Show when={explained()}><Explanation close={() => setExplained(false)} /></Show>
    </section>
  );
}

function Explanation(props: { close: () => void }) {
  const { t } = usePage();
  return (
    <Dialog class="ukd-explanation" name={t('single.title')} close={props.close}>
      <div class="ukd-head">
        <h3 class="title ukd-grow" tabindex={-1}>{t('single.multi_title')}</h3>
        <IconButton icon="close" name={t('window.close')} onClick={() => props.close()} />
      </div>
      <p>{t('single.multi_text')}</p>
      <ScreensPicture single={false} />
      <div class="ukd-head">
        <Icon name="screen" class="ukd-single-color" />
        <h3 class="title">{t('single.title')}</h3>
      </div>
      <p>{t('single.single_text')}</p>
      <ScreensPicture single={true} />
    </Dialog>
  );
}

function Display(props: { display: DisplayView; view: DisplaysView; players: readonly DisplayPlayer[]; host: DisplaysHost }) {
  const { t, tip } = usePage();
  const run = useRun();
  const id = () => props.display.id;
  const use = () => useOf(props.display, props.view);
  const name = () => t('display.label', numberOf(props.display));
  return (
    <section class="card ukd-display" aria-label={name()}>
      <div>
        <div class="ukd-head">
          <h3 class="title ukd-grow">{name()}</h3>
          <span class={['ukd-pill', { open: props.display.isOpen, fullscreen: props.display.isOpen && props.display.isFullscreen }]}>{t(stateOf(props.display))}</span>
        </div>
        {/* Always a line, so that the buttons stay where they are when it opens */}
        <p class={['small', use() === 'automatic' ? 'ukd-single-color' : 'muted', { ellipsis: use() === 'own' }]}>
          {use() === 'automatic' ? t('single.display1_opens') : use() === 'unused' ? t('single.display2_unused') : props.display.screen ?? t('displays.opens_next')}
        </p>
      </div>
      <Show when={use() !== 'automatic'}>
        <div class="ukd-row">
          <StartStop
            on={props.display.isOpen} icon="openWindow" stopIcon="close" start={t('displays.open')} stop={t('displays.close')} large={true}
            tip={use() === 'unused' ? t('single.display2_unused') : undefined} disabled={use() === 'unused' && !props.display.isOpen}
            onClick={() => run(() => (props.display.isOpen ? props.host.closeDisplay(id()) : props.host.openDisplay(id())))}
          />
          <span title={tip(t('displays.fullscreen_screen_window_drag'))}>
            <button type="button" class="button" disabled={!props.display.isOpen} onClick={() => run(() => props.host.setFullscreen(id(), !props.display.isFullscreen))}>
              <Icon name={props.display.isFullscreen ? 'exitFullscreen' : 'fullscreen'} class="md" />
              {t(props.display.isFullscreen ? 'displays.exit_fullscreen' : 'displays.fullscreen')}
            </button>
          </span>
        </div>
      </Show>
      <div class="ukd-chips">
        <For each={props.players} keyed={player => player.id}>
          {player => {
            const isHere = () => props.display.playerIds.includes(player().id);
            return (
              <span title={tip(t(player().mic ? 'displays.sing_here' : 'displays.no_mic'))}>
                <button
                  type="button" class="ukd-chip" style={{ '--player': `var(--player-${player().color})` }} aria-pressed={isHere() ? 'true' : 'false'} disabled={!player().mic}
                  onClick={() => run(() => props.host.assignPlayer(player().id, isHere() ? null : id()))}
                >
                  <span class="ukd-dot" />
                  {player().name}
                </button>
              </span>
            );
          }}
        </For>
      </div>
    </section>
  );
}
