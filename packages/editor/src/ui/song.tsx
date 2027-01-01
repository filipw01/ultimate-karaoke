/** The windows for what belongs to the song and not to its chart: tags, backups, USDB, and the duet. `files.tsx` has its folder. */
import { isDuetChart, tagSuggestions } from '@uk/chart';
import type { Singer } from '@uk/chart';
import { namesOf, noteCounts } from '@uk/editor-model';
import type { Backup, UsdbChart } from '@uk/engine-client';
import { For, Show, createMemo, createSignal } from 'solid-js';
import { nameOf } from '../notices.ts';
import { BACKUP_MINUTES } from '../song.ts';
import { say } from '../texts.ts';
import { useEditor } from './context.ts';
import { Dialog, Tool } from './controls.tsx';

// ──── Duet ────

export function DuetWindow() {
  const { session, state, t, theme } = useEditor();
  const close = () => session.openWindow(null);
  // It stays the same window while it closes
  const duet = isDuetChart(session.state.editor.chart.notes);
  const names = namesOf(session.state.editor);
  const typed = (singer: Singer) => {
    const name = nameOf(names, singer);
    return typeof name === 'string' ? name : '';
  };
  const [first, setFirst] = createSignal(typed(1));
  const [second, setSecond] = createSignal(typed(2));
  const [leaving, setLeaving] = createSignal(false);
  const [keep, setKeep] = createSignal<Singer>(1);
  const counts = createMemo(() => noteCounts(state().editor));
  const named = (singer: Singer) => say(t, nameOf(names, singer));
  const field = (singer: Singer, value: () => string, set: (text: string) => void) => (
    <label class="uke-labelled">
      <span class="small muted"><span class="uke-dot" style={{ background: theme().singers[singer] }} />{t('editor.singer_n', singer)}</span>
      <input
        type="text" class="text" placeholder={t('editor.singer_n', singer)} value={value()} data-first={singer === 1 ? '' : undefined}
        onInput={event => set(event.currentTarget.value)}
      />
    </label>
  );
  const apply = () => {
    session.song.nameSingers(first(), second());
  };
  return (
    <Dialog title={t('editor.duet')} close={close}>
      <p class="small muted">
        {duet ? `${named(1)}: ${counts()[1]} · ${named(2)}: ${counts()[2]} · ${t('editor.select_all_linked')}: ${counts().both}` : t('editor.duet_hint')}
      </p>
      <Show
        when={!leaving()}
        fallback={(
          <>
            <p>{t('editor.duet_keep')}</p>
            <div class="segments" role="group" aria-label={t('editor.duet_keep')}>
              <For each={[1, 2] as const}>
                {singer => (
                  <button type="button" aria-pressed={keep() === singer ? 'true' : 'false'} onClick={() => setKeep(singer)}>{named(singer)}</button>
                )}
              </For>
            </div>
            <p class="small">{t('editor.duet_solo_text', counts()[keep() === 1 ? 2 : 1], counts().both)}</p>
            <div class="uke-actions">
              <button type="button" class="button plain" onClick={() => setLeaving(false)}>{t('editor.cancel')}</button>
              <button
                type="button" class="button stop"
                onClick={() => session.song.makeSolo(keep())}
              >
                {t('editor.duet_solo')}
              </button>
            </div>
          </>
        )}
      >
        <form
          class="uke-form"
          onSubmit={event => {
            event.preventDefault();
            apply();
          }}
        >
          <p class="small">{t('editor.voice_description')}</p>
          <div class="uke-two">{field(1, first, setFirst)}{field(2, second, setSecond)}</div>
          <div class="uke-actions">
            <Show when={duet} fallback={<button type="button" class="button plain" onClick={close}>{t('editor.cancel')}</button>}>
              <button type="button" class="button plain" onClick={() => setLeaving(true)}>{t('editor.duet_solo')}…</button>
            </Show>
            <button type="submit" class="button go">{t(duet ? 'editor.duet_save' : 'editor.duet_make')}</button>
          </div>
        </form>
      </Show>
    </Dialog>
  );
}

// ──── Tags ────

export function TagsWindow() {
  const { session, state, t } = useEditor();
  const [typed, setTyped] = createSignal('');
  const tags = createMemo(() => state().editor.song.tags);
  const suggested = createMemo(() => tagSuggestions(state().knownTags, tags(), typed()));
  const add = (text: string) => {
    if (state().busy || !text.trim()) return;
    setTyped('');
    void session.song.addTags(text);
  };
  return (
    <Dialog title={t('editor.tags')} close={() => session.openWindow(null)}>
      <p class="small muted">{t('editor.tags_hint')}</p>
      <Show when={tags().length}>
        <div class="uke-chips">
          <For each={tags()}>
            {tag => (
              <span class="uke-chip">
                {tag}
                <Tool name={t('editor.tags_remove', tag)} icon="close" class="uke-small" disabled={state().busy} onClick={() => void session.song.removeTag(tag)} />
              </span>
            )}
          </For>
        </div>
      </Show>
      <form
        class="uke-inline"
        onSubmit={event => {
          event.preventDefault();
          add(typed());
        }}
      >
        <input
          type="text" class="text" data-first aria-label={t('editor.tags_add')} value={typed()} onInput={event => setTyped(event.currentTarget.value)}
          onKeyDown={event => {
            if (event.key !== ',') return;
            event.preventDefault();
            add(typed());
          }}
        />
        <button type="submit" class="button" disabled={state().busy || !typed().trim()}>{t('editor.tags_add')}</button>
      </form>
      <Show when={suggested().length}>
        <div class="uke-chips" role="group" aria-label={t('editor.tags_suggested')}>
          <For each={suggested()}>
            {tag => <button type="button" class="button uke-pill" disabled={state().busy} onClick={() => add(tag)}>+ {tag}</button>}
          </For>
        </div>
      </Show>
    </Dialog>
  );
}

// ──── Backups ────

interface Question {
  readonly backup: Backup;
  readonly what: 'restore' | 'delete';
}

export function BackupsWindow() {
  const { session, state, t, locale } = useEditor();
  const [asked, setAsked] = createSignal<Question | null>(null);
  const date = (ts: number) => new Date(ts).toLocaleString(locale(), { dateStyle: 'medium', timeStyle: 'short' });
  const run = async ({ backup, what }: Question) => {
    const done = await (what === 'restore' ? session.song.restoreBackup(backup.ts) : session.song.deleteBackup(backup.ts));
    if (!done) return;
    setAsked(null);
    if (what === 'restore') session.openWindow(null);
  };
  return (
    <Dialog title={t('editor.backups')} close={() => session.openWindow(null)}>
      <Show
        when={asked()}
        fallback={(
          <>
            <p class="small muted">{t('editor.backups_hint')}</p>
            <div class="setting">
              <span>{t('editor.backup_auto')}</span>
              <button
                type="button" class="toggle" role="switch" aria-label={t('editor.backup_auto')} aria-checked={state().backupRule.auto ? 'true' : 'false'}
                onClick={() => session.song.setBackupRule({ auto: !state().backupRule.auto })}
              />
            </div>
            <div class="setting">
              <span>{t('editor.backup_every')}</span>
              <div class="segments" role="group" aria-label={t('editor.backup_every')}>
                <For each={BACKUP_MINUTES}>
                  {minutes => (
                    <button
                      type="button" disabled={!state().backupRule.auto} aria-pressed={state().backupRule.everyMin === minutes ? 'true' : 'false'}
                      onClick={() => session.song.setBackupRule({ everyMin: minutes })}
                    >
                      {t('editor.minutes_n', minutes)}
                    </button>
                  )}
                </For>
              </div>
            </div>
            <div class="uke-rows">
              <Show when={state().backups?.length === 0}><p class="muted">{t('editor.backup_none')}</p></Show>
              <For each={state().backups ?? []}>
                {backup => (
                  <div class="uke-entry">
                    <span>{date(backup.ts)} <Show when={backup.is_auto}><span class="small muted">{t('editor.backup_by_app')}</span></Show></span>
                    <button type="button" class="button plain" disabled={state().busy} onClick={() => setAsked({ backup, what: 'restore' })}>
                      {t('editor.backup_restore')}
                    </button>
                    <Tool name={t('editor.delete')} icon="remove" disabled={state().busy} onClick={() => setAsked({ backup, what: 'delete' })} />
                  </div>
                )}
              </For>
            </div>
            <div class="uke-actions">
              <button type="button" class="button" disabled={state().busy} onClick={() => void session.song.backUpNow()}>{t('editor.backup_now')}</button>
            </div>
          </>
        )}
        keyed
      >
        {question => (
          <>
            <p>{t(question.what === 'restore' ? 'editor.backup_restore_text' : 'editor.backup_delete_text', date(question.backup.ts))}</p>
            <div class="uke-actions">
              <button type="button" class="button plain" disabled={state().busy} onClick={() => setAsked(null)}>{t('editor.cancel')}</button>
              <button type="button" class={['button', question.what === 'delete' ? 'stop' : 'go']} disabled={state().busy} onClick={() => void run(question)}>
                {t(question.what === 'restore' ? 'editor.backup_restore' : 'editor.delete')}
              </button>
            </div>
          </>
        )}
      </Show>
    </Dialog>
  );
}

// ──── USDB ────

const titleOf = ({ artist, title }: UsdbChart) => `${artist} – ${title}`;

/** In the inspector, until it is answered. */
export function UsdbOffer() {
  const { session, state, t } = useEditor();
  const about = (chart: UsdbChart) => [
    titleOf(chart), chart.edition, chart.language, chart.golden_notes && t('editor.usdb_golden'), t('editor.usdb_views', chart.views), chart.creator, chart.unfit && t('editor.usdb_unfit'),
  ].filter(Boolean).join(' · ');
  return (
    <section class="uke-offer" role="status">
      <span class="small muted">{t('editor.usdb_found')}</span>
      <Show when={state().offered.length > 1} fallback={<b>{state().offered[0] && about(state().offered[0]!)}</b>}>
        <label class="uke-chart-choice">
          <span aria-hidden="true">{state().chosen && about(state().chosen!)}</span>
          <select aria-label={t('editor.usdb_chart')} value={String(state().chosen?.id)} onChange={event => session.song.choose(Number(event.currentTarget.value))}>
            <For each={state().offered}>{chart => <option value={String(chart.id)}>{about(chart)}</option>}</For>
          </select>
        </label>
      </Show>
      <button type="button" class="button" onClick={() => session.openWindow('usdb')}>{t('editor.usdb_use')}</button>
      <button type="button" class="button plain" onClick={() => session.song.refuseUsdb()}>{t('editor.usdb_keep')}</button>
    </section>
  );
}

export function UsdbWindow() {
  const { session, state, t } = useEditor();
  const close = () => session.openWindow(null);
  return (
    <Dialog title={t('editor.usdb_chart')} close={close}>
      <p>{t('editor.usdb_text', state().chosen ? titleOf(state().chosen!) : '')}</p>
      <div class="uke-actions">
        <button type="button" class="button plain" data-first disabled={state().busy} onClick={close}>{t('editor.cancel')}</button>
        <button
          type="button" class="button go" disabled={state().busy || !state().chosen}
          onClick={() => void session.song.useUsdb().then(done => done && close())}
        >
          {t('editor.usdb_use')}
        </button>
      </div>
    </Dialog>
  );
}
