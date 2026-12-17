import type { JSX } from '@solidjs/web';
import { Show, createSignal, onSettled } from 'solid-js';
import type { AudioOutputHost, AudioOutputView, ChosenOutput, OutputChannel } from '../audio-host.ts';
import { LATENCY, MEDIA_STATES, isOnlySystem, outputChoices, shownKey } from '../output.ts';
import type { MediaState } from '../output.ts';
import { msText } from '../microphone.ts';
import type { Page } from '../texts.ts';
import { PageContext, createSetting, usePage, useRun } from './context.ts';
import { Dropdown, IconButton, StartStop } from './controls.tsx';
import { Fader } from './fader.tsx';
import { Icon } from './icon.tsx';

export interface AudioOutputProps {
  readonly page: Page;
  readonly view: AudioOutputView;
  readonly host: AudioOutputHost;
  /** What plays there now, if the app knows. */
  readonly playing?: { readonly [C in OutputChannel]: MediaState };
}

/**
 * Where the game and the preview play. No volume here, as in Ultrastar DJ: the faders are where the music plays. The microphones are heard on
 * the game's output. When it closes, the clicks of the sync test end.
 */
export function AudioOutput(props: AudioOutputProps) {
  return (
    <PageContext value={props.page}>
      <Panel {...props} />
    </PageContext>
  );
}

function Panel(props: AudioOutputProps) {
  const { t } = usePage();
  const run = useRun();
  onSettled(() => () => {
    if (props.view.syncTestRuns) run(() => props.host.stopSyncTest());
  });
  return (
    <div class="ukd-panel">
      <div class="ukd-actions">
        <IconButton icon="refresh" name={t('audio_output.refresh_device_list_connect')} onClick={() => run(() => props.host.refreshDevices())} />
      </div>
      <Output channel="Game" chosen={props.view.game} {...props}>
        <Latency view={props.view} host={props.host} />
      </Output>
      <Output channel="Preview" chosen={props.view.preview} {...props} />
      <Show when={isOnlySystem(props.view)}><p class="muted small">{t('audio_output.only_system')}</p></Show>
      <p class="muted small">{t('audio_output.multichannel_interfaces_are_listed')}</p>
    </div>
  );
}

function Output(props: AudioOutputProps & { channel: OutputChannel; chosen: ChosenOutput; children?: JSX.Element }) {
  const { t } = usePage();
  const run = useRun();
  const isGame = () => props.channel === 'Game';
  const state = () => MEDIA_STATES[props.playing?.[props.channel] ?? 'Idle'];
  return (
    <section class="card">
      <div class="ukd-head">
        <Icon name={isGame() ? 'game' : 'preview'} />
        <div class="ukd-grow">
          <h3 class="title">{t(isGame() ? 'audio_output.game' : 'audio_output.preview')}</h3>
          <p class="muted small">{t(isGame() ? 'audio_output.game_sub' : 'audio_output.preview_sub')}</p>
        </div>
        <Show when={state()}>{key => <span class="muted small">{t(key())}</span>}</Show>
      </div>
      <span class="label">{t('audio_output.output_device')}</span>
      <Dropdown
        name={t('audio_output.output_device')} options={outputChoices(props.view.options, props.chosen)} value={shownKey(props.chosen)}
        change={key => run(() => props.host.chooseOutput(props.channel, key))}
      />
      <Show when={props.chosen.note}>{note => <p class={['small', props.chosen.playingKey ? 'muted' : 'ukd-missing']} role="status">{note()}</p>}</Show>
      {props.children}
    </section>
  );
}

/** Folded away: calibrating the microphones sets the scoring already; this only matters for speakers that play late (TV, Bluetooth). */
function Latency(props: { view: AudioOutputView; host: AudioOutputHost }) {
  const { t, tip } = usePage();
  const run = useRun();
  const [open, setOpen] = createSignal(false);
  const latency = createSetting(() => props.view.latencyMs, ms => props.host.setLatency(ms));
  const text = () => msText(latency.value());
  return (
    <>
      <button type="button" class="ukd-fold" aria-expanded={open() ? 'true' : 'false'} title={tip(t('audio_output.how_much_later_speakers'))} onClick={() => setOpen(now => !now)}>
        <Icon name={open() ? 'down' : 'right'} class="sm" />
        <span class="ukd-grow">{t('audio_output.lyrics_ahead')}</span>
        <span class="muted small">{text()}</span>
      </button>
      <Show when={open()}>
        <p class="muted small">{t('audio_output.lyrics_ahead_hint')}</p>
        <div class="ukd-faders">
          <span class="label">{t('audio_output.latency')}</span>
          <Fader
            name={t('audio_output.latency')} tip={t('audio_output.how_much_later_speakers')} range={LATENCY} value={latency.value()} text={text()}
            onInput={latency.set}
          />
          <span class="muted ukd-value">{text()}</span>
        </div>
        <div>
          <StartStop
            on={props.view.syncTestRuns} icon="sync" start={t('audio_output.test_sync')} stop={t('audio_output.stop_test')}
            tip={props.view.syncTestBlocked ?? t(props.view.syncTestRuns ? 'audio_output.stop_clicks' : 'audio_output.test_sync_tip')}
            disabled={!props.view.syncTestRuns && props.view.syncTestBlocked !== null}
            onClick={() => run(() => (props.view.syncTestRuns ? props.host.stopSyncTest() : props.host.startSyncTest()))}
          />
        </div>
      </Show>
    </>
  );
}
