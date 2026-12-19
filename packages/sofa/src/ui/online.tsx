import { Show, createSignal } from 'solid-js';
import { useRun } from '@uk/dj-panels/src/ui/context.ts';
import { MODES } from '../room.ts';
import type { Account, RoomPanels, TextsMode } from '../settings-host.ts';
import { usePage } from './context.tsx';
import { PageHead } from './page-head.tsx';
import { Box, Button, Segmented } from './parts.tsx';
import { Action, Row, SwitchRow } from './rows.tsx';

function Login(p: RoomPanels['online'] & { account: Account }) {
  const { t } = usePage();
  const run = useRun();
  const [name, setName] = createSignal('');
  const [password, setPassword] = createSignal('');
  const [busy, setBusy] = createSignal(false);
  const app = () => p.account === 'app';
  async function login() {
    setBusy(true);
    try { await p.host.login(p.account, name().trim(), password()); }
    finally { setPassword(''); setBusy(false); }
  }
  return <Show when={p.view.accounts[p.account]} fallback={
    <div class="uks-actions">
      <input class="uks-input" autocomplete="off" aria-label={t('sources.username')} placeholder={t('sources.username')}
        value={name()} onInput={e => setName(e.currentTarget.value)} />
      <input class="uks-input" autocomplete="off" type="password" aria-label={t('sources.password')} placeholder={t('sources.password')}
        value={password()} onInput={e => setPassword(e.currentTarget.value)} />
      <Button disabled={busy() || !name().trim() || !password()} onClick={() => run(login)}>{t('sources.connect')}</Button>
      <Show when={!app() && p.view.accounts.app}><Action name={t('room.reuse')} disabled={busy()} run={() => p.host.useAppLogin()} /></Show>
    </div>
  }>{user =>
    <Row name={user()}><Action name={t(app() ? 'room.disconnect' : 'room.signOut')} disabled={app() && p.view.syncing} run={() => p.host.logout(p.account)} /></Row>
  }</Show>;
}

export function Online(p: RoomPanels['online']) {
  const { t } = usePage();
  const run = useRun();
  return <>
    <PageHead title={t('settings.page.online')} />
    <Box title={t('room.youtube')}>
      <Row name={p.view.version ?? t('settings.ytdlp_not_found')}>
        <Action name={p.view.updateTo ? t('settings.ytdlp_update_to', p.view.updateTo) : t('settings.ytdlp_check')}
          disabled={p.view.updating} run={() => p.host.updateYtDlp()} />
      </Row>
    </Box>
    <Box title={t('room.serviceApp')}>
      <Login {...p} account="app" />
      <Show when={p.view.accounts.app}>
        <SwitchRow name={t('room.enabled')} on={p.view.enabled} change={on => p.host.setEnabled(on)} />
        <div class="uks-actions">
          <Action name={t(p.view.syncing ? 'sources.stop_sync' : 'sources.sync')} run={() => p.view.syncing ? p.host.stopSync() : p.host.syncUsdb(false)} />
          <Action name={t('room.sync')} disabled={p.view.syncing} run={() => p.host.syncUsdb(true)} />
        </div>
      </Show>
    </Box>
    <Box title={t('room.texts')}>
      <Segmented name={t('room.texts')} value={p.view.mode} options={(Object.keys(MODES) as TextsMode[]).map(value => ({ value, label: t(MODES[value]) }))}
        change={mode => run(() => p.host.setTextsMode(mode))} />
      <SwitchRow name={t('room.pause')} hint={p.view.progress} on={p.view.paused} change={on => p.host.setPaused(on)} />
      <Row name={p.view.folder ?? t('room.default')}>
        <Action name={t('room.choose')} run={() => p.host.chooseTextsFolder()} />
        <Action name={t('room.show')} run={() => p.host.showTextsFolder()} />
        <Action name={t('room.reset')} disabled={!p.view.folder} run={() => p.host.resetTextsFolder()} />
      </Row>
    </Box>
    <Box title={t('room.serviceEngine')}><Login {...p} account="engine" /></Box>
  </>;
}
