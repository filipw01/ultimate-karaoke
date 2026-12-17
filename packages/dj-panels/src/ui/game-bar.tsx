import { Show } from 'solid-js';
import { percentText } from '../microphone.ts';
import type { GamePlayerHost, GamePlayerView } from '../player-host.ts';
import type { Page } from '../texts.ts';
import { PageContext, createSetting, usePage, useRun } from './context.ts';
import { IconButton } from './controls.tsx';
import { Speed, SongFader } from './game-player.tsx';
import { Icon } from './icon.tsx';

export interface GameBarProps {
  readonly page: Page;
  readonly view: GamePlayerView;
  /** Of the game's output, from the `AudioView`. */
  readonly volume: number;
  readonly host: GamePlayerHost;
  readonly backToDj: () => void;
}

/** The DJ's controls over the game in single-screen mode: for the song that runs, then the way back from the scores. */
export function GameBar(props: GameBarProps) {
  const isSong = () => props.view.state === 'Playing' || props.view.state === 'Paused';
  return (
    <PageContext value={props.page}>
      <Show when={isSong() || props.view.state === 'Score'}>
        <div
          class="ukd-transport ukd-bar" data-theme="dark" role="toolbar" aria-label={props.page.t('single.title')}
          onFocusIn={event => {
            // The keys are the game's: a button with the focus would answer the release of the Space that just paused
            if (event.target instanceof HTMLElement) event.target.blur();
          }}
        >
          <Show when={isSong()} fallback={<Back backToDj={props.backToDj} />}><Controls {...props} /></Show>
        </div>
      </Show>
    </PageContext>
  );
}

function Back(props: { backToDj: () => void }) {
  const { t, tip } = usePage();
  return (
    <button type="button" class="button" title={tip(t('single.tip_back'))} onClick={() => props.backToDj()}>
      <Icon name="back" class="md" />
      {t('single.back_to_dj')}
    </button>
  );
}

function Controls(props: GameBarProps) {
  const { t, tip } = usePage();
  const run = useRun();
  const isPaused = () => props.view.state === 'Paused';
  const pauseTip = () => t(isPaused() ? 'single.tip_continue' : 'single.tip_pause');
  const volume = createSetting(() => props.volume, gain => props.host.setVolume(gain));
  return (
    <>
      <button
        type="button" class={['button', 'ukd-round', { go: isPaused() }]} title={tip(pauseTip())} aria-label={pauseTip()}
        onClick={() => run(() => (isPaused() ? props.host.resume() : props.host.pause()))}
      >
        <Icon name={isPaused() ? 'play' : 'pause'} class="ukd-large" />
      </button>
      <button
        type="button" class="button stop ukd-round" title={tip(t('single.tip_stop'))} aria-label={t('single.tip_stop')} disabled={!props.view.canStop}
        onClick={() => run(() => props.host.stop())}
      >
        <Icon name="stop" />
      </button>
      <IconButton
        icon="forward" large={true} name={`${t('game_player.skip_forward')} (→)`} disabled={!props.view.canSkip} onClick={() => run(() => props.host.skipForward())}
      />
      <IconButton
        icon="skipNext" large={true} name={`${t('game_player.skip_to_lyrics_tip')} (${t('keys.shift')}+→)`} disabled={!props.view.canSkipToLyrics}
        onClick={() => run(() => props.host.skipToLyrics())}
      />
      <div class="ukd-bar-volume">
        <Icon name="volume" class="md" />
        <SongFader volume={volume.value()} set={volume.set} tip={t('single.tip_volume')} onLevels={props.host.onLevels} />
        <span class="ukd-value">{percentText(volume.value())}</span>
      </div>
      <Speed view={props.view} host={props.host} />
    </>
  );
}
