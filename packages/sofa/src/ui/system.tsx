import { For, Show, createMemo } from 'solid-js';
import { useRun } from '@uk/dj-panels/src/ui/context.ts';
import { shortcuts } from '../shortcuts.ts';
import type { LanguageCode, RoomPanels } from '../settings-host.ts';
import { usePage } from './context.tsx';
import { PageHead } from './page-head.tsx';
import { Box, Segmented } from './parts.tsx';
import { Action, Row, SwitchRow } from './rows.tsx';

export function Language(p: RoomPanels['language']) {
  const { t } = usePage();
  const run = useRun();
  return <>
    <PageHead title={t('settings.page.language')} />
    <Box title={t('settings.language')}>
      <Segmented<LanguageCode> name={t('settings.language')} value={p.view.language}
        options={[{ value: 'en', label: t('room.english') }, { value: 'pl', label: t('room.polish') }]}
        change={code => run(() => p.host.chooseLanguage(code))} />
      <SwitchRow name={t('settings.show_tooltips')} hint={t('settings.explanations_when_hovering_buttons')}
        on={p.view.tooltips} change={tooltips => p.host.changeSettings({ tooltips })} />
    </Box>
  </>;
}

export function Shortcuts(p: RoomPanels['shortcuts']) {
  const { t } = usePage();
  const keys = createMemo(() => shortcuts(t));
  return <>
    <PageHead title={t('settings.page.shortcuts')} />
    <div class="uks-shortcuts"><For each={p.groups}>{group =>
      <Box title={t(group)}><For each={keys()[group]}>{([key, label]) =>
        <div><kbd>{key}</kbd><span>{t(label)}</span></div>
      }</For></Box>
    }</For></div>
  </>;
}

export function Log(p: RoomPanels['log']) {
  const { t } = usePage();
  return <>
    <PageHead title={t('settings.page.log')} />
    <Box title={t('settings.logs_data')}>
      <p class="uks-note">{t('settings.log_records_what_app')}</p>
      <div class="uks-actions">
        <Action name={t('settings.today_s_log')} run={() => p.host.openTodaysLog()} />
        <Action name={t('settings.log_folder')} run={() => p.host.openLogFolder()} />
        <Action name={t('settings.app_data')} run={() => p.host.openDataFolder()} />
        <Action name={t('room.engineLog')} run={() => p.host.openEngineLog()} />
        <Show when={p.view.crashes > 0}><Action name={p.view.crashes === 1 ? t('settings.crash_report_one') : t('settings.crash_reports', p.view.crashes)}
          run={() => p.host.openCrashReports()} /></Show>
      </div>
    </Box>
    <Box title={t('settings.backup')}>
      <Row name={t('room.backupHint')}>
        <Action name={t('settings.back_up')} run={() => p.host.backUp()} />
        <Action name={t('settings.restore')} run={() => p.host.restore()} />
      </Row>
    </Box>
    <Box title={t('room.transfer')}>
      <Show when={p.view.canTakeOver}><Row name={t('room.dj')} hint={t('party.take_over_about')}>
        <Action name={t('party.take_over')} run={() => p.host.takeOverUltrastarDj()} />
      </Row></Show>
      <Row name={t('room.creator')} hint={t('import.about')}><Action name={t('import.open')} run={() => p.host.importProjects()} /></Row>
      <Show when={p.view.restartNeeded}><Row name={t('party.restart_needed')}><Action name={t('settings.quit_now')} run={() => p.host.quit()} /></Row></Show>
    </Box>
  </>;
}
