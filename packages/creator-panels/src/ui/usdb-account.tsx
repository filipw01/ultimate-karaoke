/** The engine's own USDB login. With it the editor offers the chart USDB has of a song. For the app's settings. */
import type { UsdbAccount as Account } from '@uk/engine-client';
import { Show, createSignal, onSettled } from 'solid-js';
import type { CreatorHost } from '../host.ts';
import type { Page } from '../texts.ts';
import { AroundContext, Problem, createRun, useAround } from './parts.tsx';

export interface UsdbAccountProps {
  readonly page: Page;
  readonly host: CreatorHost;
  /** The app's own login, if it has one: its name, and how the engine gets it without its password coming into the page. */
  readonly ofApp?: { readonly username: string; readonly use: () => Promise<Account> } | undefined;
}

export function UsdbAccount(props: UsdbAccountProps) {
  return <AroundContext value={{ page: props.page, host: props.host }}><AccountForm {...props} /></AroundContext>;
}

function AccountForm(props: UsdbAccountProps) {
  const { page: { t }, host } = useAround();
  const { busy, problem, run } = createRun();
  const [account, setAccount] = createSignal<Account | null>(null);
  const [name, setName] = createSignal('');
  const [password, setPassword] = createSignal('');
  const take = (ask: () => Promise<Account>) => run(async () => {
    const now = await ask();
    setAccount(() => now);
    setPassword('');
    if (now.username) setName(now.username);
  });
  const look = () => take(() => host.ask(engine => engine.getUsdbAccount()));
  const save = (username: string, secret: string) => take(() => host.ask(engine => engine.setUsdbAccount(username, secret)));
  onSettled(() => void look());
  return (
    <section class="ukc-search" aria-label={t('create.usdb')}>
      <p class="small muted">{t('create.usdb_about')}</p>
      <Show
        when={account()}
        fallback={<Show when={!busy()}><div class="ukc-row"><button type="button" class="button" onClick={() => void look()}>{t('create.again')}</button></div></Show>}
      >
        {now => (
          <Show
            when={now().configured}
            fallback={(
              <form
                class="ukc-search" onSubmit={event => {
                  event.preventDefault();
                  if (name().trim() && password()) void save(name().trim(), password());
                }}
              >
                <Show when={props.ofApp}>
                  {own => (
                    <div class="ukc-row">
                      <button type="button" class="button" data-do="of-app" disabled={busy()} onClick={() => void take(() => own().use())}>{t('create.usdb_of_app', own().username)}</button>
                    </div>
                  )}
                </Show>
                <div class="ukc-names">
                  <input class="text" aria-label={t('create.usdb_name')} placeholder={t('create.usdb_name')} autocomplete="username" spellcheck={false} value={name()} onInput={event => setName(event.currentTarget.value)} />
                  <input class="text" type="password" aria-label={t('create.usdb_password')} placeholder={t('create.usdb_password')} autocomplete="current-password" value={password()} onInput={event => setPassword(event.currentTarget.value)} />
                </div>
                <p class="small muted">{t('create.usdb_kept')}</p>
                <div class="ukc-row"><button class="button go" disabled={busy() || !name().trim() || !password()}>{t(busy() ? 'create.usdb_signing_in' : 'create.usdb_sign_in')}</button></div>
              </form>
            )}
          >
            <div class="setting">
              <span>{t('create.usdb_signed_in', now().username)}</span>
              <button type="button" class="button" data-do="sign-out" disabled={busy()} onClick={() => void save('', '')}>{t('create.usdb_sign_out')}</button>
            </div>
          </Show>
        )}
      </Show>
      <Problem text={problem()} />
    </section>
  );
}
