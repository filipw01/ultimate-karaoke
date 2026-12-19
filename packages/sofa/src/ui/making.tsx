import { For, Show, createSignal } from 'solid-js';
import { Dropdown } from '@uk/dj-panels/src/ui/controls.tsx';
import { useRun } from '@uk/dj-panels/src/ui/context.ts';
import { HEIGHTS, MIC_GAIN, MINUTES, TOLERANCE, TOOLS, toggle } from '../room.ts';
import { linear } from '../slider.ts';
import type { RoomPanels } from '../settings-host.ts';
import { usePage } from './context.tsx';
import { PageHead } from './page-head.tsx';
import { Box, Segmented } from './parts.tsx';
import { Action, Range, Row, SwitchRow } from './rows.tsx';

const height = linear({ min: 0, max: 3, step: 1, reset: 2 }, n => HEIGHTS[n] + 'p');
const interval = linear({ min: 0, max: 3, step: 1, reset: 1 }, n => MINUTES[n] + ' min');

export function Making(p: RoomPanels['making']) {
  const { t } = usePage();
  const run = useRun();
  const [tools, showTools] = createSignal(false);
  return <>
    <PageHead title={t('settings.page.making')}>
      <Segmented name={t('settings.page.making')} value={tools() ? 'tools' : 'format'}
        options={[{ value: 'format', label: t('room.format') }, { value: 'tools', label: t('room.tools') }]}
        change={v => showTools(v === 'tools')} />
    </PageHead>
    <Show when={tools()} fallback={<>
      <Box class="uks-making" title={t('room.format')}>
        <Range name={t('room.height')} value={HEIGHTS.findIndex(v => v === p.view.videoHeight)} scale={height}
          change={n => p.host.changeSettings({ videoHeight: HEIGHTS[n]! })} />
        <Row name={t('room.audio')}>
          <Segmented<'mp3' | 'ogg'> name={t('room.audio')} value={p.view.audioFormat}
            options={[{ value: 'mp3', label: t('room.mp3') }, { value: 'ogg', label: t('room.ogg') }]}
            change={audioFormat => run(() => p.host.changeSettings({ audioFormat }))} />
        </Row>
        <Row name={t('room.destination')} hint={p.view.folder}><Action name={t('room.choose')} run={() => p.host.chooseFolder()} /></Row>
        <Row name={t('room.songLang')}><Dropdown name={t('room.songLang')} value={p.view.language} options={p.view.languages}
          change={language => run(() => p.host.changeSettings({ language }))} /></Row>
      </Box>
      <Box class="uks-making" title={t('room.engine')}>
        <SwitchRow name={t('room.runningEngine')} on={p.view.running} change={on => p.host.setRunning(on)} />
        <SwitchRow name={t('room.queue')} on={p.view.paused} change={on => p.host.setPaused(on)} />
        <Row name={t('room.models')}>
          <Action name={t('room.download')} disabled={!p.view.running} run={() => p.host.openModelDownloads()} />
          <Action name={t('room.storage')} disabled={!p.view.running} run={() => p.host.openStorage()} />
        </Row>
      </Box>
      <Box class="uks-making" title={t('room.editor')}>
        <SwitchRow name={t('room.auto')} on={p.view.auto} change={auto => p.host.changeSettings({ auto })} />
        <Range name={t('room.interval')} disabled={!p.view.auto} scale={interval} value={MINUTES.findIndex(m => m === p.view.everyMin)}
          change={n => p.host.changeSettings({ everyMin: MINUTES[n]! })} />
        <Row name={t('room.mic')}><Dropdown name={t('room.mic')} value={p.view.micId ?? ''}
          options={[{ value: '', label: t('room.default') }, ...p.view.microphones]}
          change={id => run(() => p.host.changeSettings({ micId: id || null }))} /></Row>
        <Range name={t('editor.mic_gain')} value={p.view.micGain} scale={MIC_GAIN} change={micGain => p.host.changeSettings({ micGain })} />
        <Range name={t('room.tolerance')} value={p.view.tolerance} scale={TOLERANCE} change={tolerance => p.host.changeSettings({ tolerance })} />
        <SwitchRow name={t('editor.pitch_line')} on={p.view.pitchLine} change={pitchLine => p.host.changeSettings({ pitchLine })} />
      </Box>
    </>}>
      <Box class="uks-making" title={t('room.tools')}>
        <div class="uks-columns"><For each={Object.entries(TOOLS)}>{([id, key]) =>
          <SwitchRow name={t(key)} on={!p.view.hidden.includes(id)} change={() => p.host.changeSettings({ hidden: toggle(p.view.hidden, id) })} />
        }</For></div>
      </Box>
    </Show>
  </>;
}
