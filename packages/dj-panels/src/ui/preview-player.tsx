import { Show, createEffect, onSettled } from 'solid-js';
import type { DjMicView } from '../audio-host.ts';
import { MICROPHONE, MUSIC, amplitudeOfVolume } from '../meter.ts';
import { MIX, mixLevel, percentText } from '../microphone.ts';
import { VOLUME } from '../player.ts';
import { djMicSwitchTip, previewTimes } from '../preview.ts';
import type { PreviewHost, PreviewKey, PreviewLevels, PreviewView, PreviewWindow } from '../preview-host.ts';
import type { Page } from '../texts.ts';
import { PageContext, createSetting, usePage, useRun } from './context.ts';
import { IconButton } from './controls.tsx';
import { Fader } from './fader.tsx';
import type { Hear } from './fader.tsx';
import { Icon } from './icon.tsx';
import { Progress, Spinner, VideoBox } from './picture.tsx';

export interface PreviewPlayerProps {
  readonly page: Page;
  readonly view: PreviewView;
  /** Of the preview's output, from the `AudioView`. */
  readonly volume: number;
  readonly djMic: DjMicView;
  readonly host: PreviewHost;
  readonly window?: PreviewWindow;
}

/** The DJ listens to a song in the headphones, then puts it in the queue or on the stage. Above the queue, always there. */
export function PreviewPlayer(props: PreviewPlayerProps) {
  return (
    <PageContext value={props.page}>
      <Player {...props} />
    </PageContext>
  );
}

function Player(props: PreviewPlayerProps) {
  const { t, tip } = usePage();
  const run = useRun();
  const song = () => props.view.song;
  const withKey = (text: string, key: PreviewKey): string => {
    const keys = props.window?.keys?.[key];
    return keys ? `${text} (${keys})` : text;
  };
  return (
    <section class="ukd-preview" aria-label={t('preview.preview_player')}>
      <h3 class="label">{t('preview.preview_player')}</h3>
      <div class="ukd-preview-body">
        <Picture {...props} />
        <div class={{ 'ukd-pending': props.view.isLoading }}>
          <p class="title ellipsis">{song()?.title ?? t('game_player.no_song')}</p>
          <p class="muted ellipsis">{song()?.artist ?? t('preview.double_click')}</p>
        </div>
        <div class="ukd-transport">
          <button
            type="button" class={['button', 'ukd-round', { go: !props.view.isPlaying }]} title={tip(withKey(t('preview.play_pause'), 'play'))} aria-label={t('preview.play_pause')}
            disabled={!song() || props.view.isLoading} onClick={() => run(() => props.host.toggle())}
          >
            <Icon name={props.view.isPlaying ? 'pause' : 'play'} class="ukd-large" />
          </button>
          <button type="button" class="button" title={tip(withKey(t('preview.add_song_end_queue'), 'queue'))} disabled={!song()} onClick={() => run(() => props.host.addToQueue())}>
            <Icon name="queue" class="md" />
            {t('preview.queue')}
          </button>
          <span title={tip(withKey(t(props.view.canLoad ? 'game_player.load_tip' : 'game_player.load_blocked'), 'load'))}>
            <button type="button" class="button" disabled={!song() || !props.view.canLoad} onClick={() => run(() => props.host.loadIntoGame())}>
              <Icon name="player" class="md" />
              {t('preview.load')}
            </button>
          </span>
        </div>
        <Faders {...props} tip={withKey(t('shortcuts.preview_volume'), 'volume')} />
      </div>
    </section>
  );
}

function Picture(props: PreviewPlayerProps) {
  const { t } = usePage();
  const run = useRun();
  return (
    <div class="ukd-picture">
      <Show when={props.view.song && !props.view.showsVideo && props.view.picture}>{picture => <img src={picture()} alt="" draggable="false" />}</Show>
      <Show when={props.view.showsVideo}><VideoBox tell={box => props.window?.videoBox?.(box)} /></Show>
      <Show when={!props.view.song && !props.view.isLoading}><Icon name="game" class="ukd-large" /></Show>
      <Show when={props.view.isLoading}>
        <Spinner name={t('game_player.song_loading')} />
        {/* A slow connection may never deliver */}
        <IconButton icon="close" class="ukd-cancel" name={t('player.cancel_loading')} onClick={() => run(() => props.host.cancelLoad())} />
      </Show>
      <Show when={props.view.song && props.view.lengthSec > 0}>
        <Progress
          times={() => previewTimes(props.view, props.host.nowSec())} tip={t('preview.click_drag_jump')} canSeek={true}
          seek={fraction => run(() => props.host.seek(fraction * props.view.lengthSec))}
        />
      </Show>
    </div>
  );
}

/** The preview's volume, and the DJ's microphone once one is chosen. */
function Faders(props: PreviewPlayerProps & { tip: string }) {
  const { t, tip } = usePage();
  const run = useRun();
  const volume = createSetting(() => props.volume, gain => props.host.setVolume(gain));
  const micVolume = createSetting(() => props.djMic.volume, value => props.host.setDjMicVolume(value));
  let passes = { preview: 0, mic: 0 };
  let hearPreview: Hear = () => {};
  let hearMic: Hear = () => {};
  createEffect(() => ({ preview: amplitudeOfVolume(volume.value()), mic: micVolume.value() }), now => void (passes = now));
  onSettled(() => props.host.onLevels(({ preview, djMic }: PreviewLevels) => {
    // Measured before the volume
    hearPreview(preview * passes.preview);
    hearMic(djMic ? mixLevel(djMic, passes.mic) : 0);
  }));
  const isLive = () => props.djMic.on || props.djMic.connecting;
  return (
    <div class="ukd-preview-faders">
      <Icon name="preview" class="md" />
      <Fader
        name={t('shortcuts.preview_volume')} tip={props.tip} range={VOLUME} value={volume.value()} text={percentText(volume.value())} onInput={volume.set}
        meter={{ scale: MUSIC, hear: hear => (hearPreview = hear) }}
      />
      <span class="muted ukd-value">{percentText(volume.value())}</span>
      <Show when={props.djMic.mic}>
        {/* Red while it is live: that must be seen */}
        <span title={tip(t(djMicSwitchTip(props.djMic)))}>
          <button
            type="button" class={['icon-button', 'ukd-dj-mic', { live: props.djMic.on }]} aria-label={t(djMicSwitchTip(props.djMic))} aria-pressed={props.djMic.on ? 'true' : 'false'}
            disabled={!isLive() && !props.djMic.canTurnOn} onClick={() => run(() => props.host.toggleDjMic())}
          >
            <Show when={props.djMic.connecting} fallback={<Icon name={props.djMic.on ? 'mic' : 'micOff'} class="md" />}><span class="ukd-spinner small" /></Show>
          </button>
        </span>
        <Fader
          name={t('dj_mic.title')} tip={t('dj_mic.volume_tip')} range={MIX} value={micVolume.value()} text={percentText(micVolume.value())} onInput={micVolume.set}
          meter={{ scale: MICROPHONE, hear: hear => (hearMic = hear) }}
        />
        <span class="muted ukd-value">{percentText(micVolume.value())}</span>
      </Show>
    </div>
  );
}
