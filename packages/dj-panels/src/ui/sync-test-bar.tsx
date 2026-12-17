import { onSettled } from 'solid-js';
import type { AudioOutputHost, AudioOutputView } from '../audio-host.ts';
import { msText } from '../microphone.ts';
import { LATENCY } from '../output.ts';
import type { Page } from '../texts.ts';
import { PageContext, createSetting, usePage, useRun } from './context.ts';
import { Fader } from './fader.tsx';
import { Icon } from './icon.tsx';

export interface SyncTestBarProps {
  readonly page: Page;
  readonly view: AudioOutputView;
  readonly host: Pick<AudioOutputHost, 'setLatency' | 'stopSyncTest'>;
}

/**
 * Over the flashes of the sync test, which cover the Audio Output panel: its fader, to be moved while looking at them, and the end of the
 * test. The fader has the focus, for the arrow keys. Mount it while `syncTestRuns`.
 */
export function SyncTestBar(props: SyncTestBarProps) {
  return (
    <PageContext value={props.page}>
      <Bar view={props.view} host={props.host} />
    </PageContext>
  );
}

function Bar(props: Omit<SyncTestBarProps, 'page'>) {
  const { t, tip } = usePage();
  const run = useRun();
  let bar!: HTMLDivElement;
  const latency = createSetting(() => props.view.latencyMs, ms => props.host.setLatency(ms));
  const text = () => msText(latency.value());
  onSettled(() => bar.querySelector<HTMLElement>('.knob')?.focus());
  return (
    <div class="ukd-transport ukd-bar" data-theme="dark" role="toolbar" aria-label={t('audio_output.test_sync')} ref={el => (bar = el)}>
      <div class="ukd-bar-latency">
        <span class="label">{t('audio_output.latency')}</span>
        <Fader name={t('audio_output.latency')} tip={t('audio_output.how_much_later_speakers')} range={LATENCY} value={latency.value()} text={text()} onInput={latency.set} />
        <span class="ukd-value">{text()}</span>
      </div>
      <button type="button" class="button stop" title={tip(`${t('audio_output.stop_clicks')} (Esc)`)} onClick={() => run(() => props.host.stopSyncTest())}>
        <Icon name="stop" class="sm" />
        {t('audio_output.stop_test')}
      </button>
    </div>
  );
}
