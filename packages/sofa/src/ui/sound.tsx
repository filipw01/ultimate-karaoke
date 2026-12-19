/** The page Sound and timing, as drawn: one output and its channels, how late it plays, and the volumes. No preview output, no DJ microphone. */
import { For, Show, onSettled } from 'solid-js';
import { outputChoices } from '@uk/dj-panels/src/output.ts';
import { createSetting, useRun } from '@uk/dj-panels/src/ui/context.ts';
import { Dropdown } from '@uk/dj-panels/src/ui/controls.tsx';
import { LAST_NAMES, OUTPUT_BACK_NAMES, OUTPUT_GONE_NAMES, VOLUME_NAMES } from '../names.ts';
import { VOLUMES } from '../settings-host.ts';
import type { SoundHost, SoundView, VolumeKey } from '../settings-host.ts';
import { LATENCY, VOLUME, volumeDb } from '../slider.ts';
import { usePage } from './context.tsx';
import { PageHead, useWindow } from './page-head.tsx';
import { Box, Button, Segmented, Toggle } from './parts.tsx';
import { Slider } from './slider.tsx';

export interface SoundProps {
  readonly view: SoundView;
  readonly host: SoundHost;
}

export function Sound(props: SoundProps) {
  const { t } = usePage();
  const run = useRun();
  const latency = createSetting(() => props.view.latencyMs, ms => props.host.setLatency(ms));
  onSettled(() => () => {
    if (props.view.syncTestRuns) run(() => props.host.stopSyncTest());
  });
  return (
    <>
      <PageHead title={t('settings.page.sound')} description={t('sound.summary', props.view.output.name)} />
      <div class="uks-two even">
        <Box title={t('sound.where')}>
          <div class="uks-fields">
            <span>{t('sound.output')}</span>
            <span class="uks-line">
              <Dropdown name={t('sound.output')} options={outputChoices(props.view.options, props.view.output)} value={props.view.output.key} change={key => run(() => props.host.chooseOutput(key))} />
              <Show when={props.view.channels}>
                {channels => (
                  <span class="uks-narrow">
                    <Dropdown
                      name={t('sound.channels')} options={channels().options.map(({ key, label }) => ({ value: key, label }))} value={channels().key}
                      change={key => run(() => props.host.chooseChannels(key))}
                    />
                  </span>
                )}
              </Show>
              <Button onClick={() => run(() => props.host.refreshDevices())}>{t('sound.refresh')}</Button>
            </span>
            <Show when={props.view.output.note}>{note => <><span /><span class="warn" role="status">{note()}</span></>}</Show>
            <span>{t('sound.gone')}</span>
            <Segmented
              name={t('sound.gone')} value={props.view.outputGone}
              options={(['StandIn', 'Pause'] as const).map(value => ({ value, label: t(OUTPUT_GONE_NAMES[value]) }))} change={value => run(() => props.host.setOutputGone(value))}
            />
            <span>{t('sound.back')}</span>
            <Segmented
              name={t('sound.back')} value={props.view.outputBack}
              options={(['BetweenSongs', 'Ask'] as const).map(value => ({ value, label: t(OUTPUT_BACK_NAMES[value]) }))} change={value => run(() => props.host.setOutputBack(value))}
            />
          </div>
        </Box>
        <Box title={t('sound.latency')}>
          <div class="uks-line">
            <Slider
              name={t('sound.latency')} scale={LATENCY} value={latency.value()} onInput={latency.set}
              marks={[
                { value: 0, label: '0' }, { value: 15, label: t('sound.scale.cable') }, { value: 100, label: t('sound.scale.tv') },
                { value: 225, label: t('sound.scale.bluetooth') }, { value: 400, label: LATENCY.text(400) },
              ]}
            />
            <Button
              kind={props.view.syncTestRuns ? 'yellow' : undefined} disabled={!props.view.syncTestRuns && props.view.syncTestBlocked !== null} tip={props.view.syncTestBlocked ?? undefined}
              onClick={() => run(() => (props.view.syncTestRuns ? props.host.stopSyncTest() : props.host.startSyncTest()))}
            >
              {t(props.view.syncTestRuns ? 'sound.stop_sync' : 'sound.test_sync')}
            </Button>
          </div>
          <p class="uks-note">{t('sound.sync_note')}</p>
          <p class="uks-line">
            {t('sound.hold_picture')}
            <Toggle name={t('sound.hold_picture')} on={props.view.holdPicture} change={on => run(() => props.host.setHoldPicture(on))} />
            <span class="uks-dim">{t('sound.hold_picture_note')}</span>
          </p>
        </Box>
      </div>
      <Box title={t('sound.volume')} class="uks-volumes">
        <For each={VOLUMES}>{key => <VolumeRow which={key} view={props.view} host={props.host} />}</For>
      </Box>
      <div class="uks-two even">
        <Box title={t('sound.phones')}>
          <div class="uks-fields wide">
            <span>{t('sound.phones.anyone')}</span>
            <span><Toggle name={t('sound.phones.anyone')} on={props.view.phoneVolumes} change={on => run(() => props.host.setPhoneVolumes(on))} /></span>
            <span>{t('sound.phones.last')}</span>
            <Segmented
              name={t('sound.phones.last')} value={props.view.phoneVolumesLast} disabled={!props.view.phoneVolumes}
              options={(['Song', 'Changed'] as const).map(value => ({ value, label: t(LAST_NAMES[value]) }))} change={value => run(() => props.host.setPhoneVolumesLast(value))}
            />
          </div>
        </Box>
        <Delays view={props.view} />
      </div>
    </>
  );
}

function VolumeRow(props: { which: VolumeKey; view: SoundView; host: SoundHost }) {
  const { t } = usePage();
  const volume = createSetting(() => props.view.volumes[props.which], gain => props.host.setVolume(props.which, gain));
  const [name, note] = VOLUME_NAMES[props.which];
  return (
    <div class="uks-volume">
      <b>{t(name)}<small>{t(note, props.view.oneTrackSongs.count, props.view.oneTrackSongs.of)}</small></b>
      <Slider name={t(name)} scale={VOLUME} value={volume.value()} onInput={volume.set} />
      <span class="uks-db">{volumeDb(volume.value())}</span>
    </div>
  );
}

function Delays(props: { view: SoundView }) {
  const { t } = usePage();
  const settings = useWindow();
  return (
    <Box title={t('sound.delays')}>
      <div class="uks-line">
        <span class="uks-grow">
          {t('sound.delays.calibrated', props.view.micDelays.calibrated, props.view.output.name)}
          <Show when={props.view.micDelays.estimated > 0}>
            {' · '}<span class="warn">{t('sound.delays.estimated', props.view.micDelays.estimated)}</span>
          </Show>
        </span>
        <Button onClick={() => settings.open('microphones')}>{t('sound.open_mics')}</Button>
      </div>
    </Box>
  );
}
