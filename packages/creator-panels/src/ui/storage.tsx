/** What the engine keeps on the disk: projects, models and leftovers. Before something is deleted the user reads what is lost with it. */
import type { JSX } from '@solidjs/web';
import type { StorageInfo } from '@uk/engine-client';
import { For, Show, createMemo, createSignal, onSettled } from 'solid-js';
import { fileName, moment, size } from '../format.ts';
import type { CreatorHost } from '../host.ts';
import { isShared, purposeOf, staysOf } from '../storage.ts';
import type { Purpose, StoredModel, StoredProject } from '../storage.ts';
import type { Page, TextKey } from '../texts.ts';
import { AroundContext, Confirm, Dialog, IconButton, Problem, Select, createRun, useAround } from './parts.tsx';
import type { Question } from './parts.tsx';

export interface StorageProps {
  readonly page: Page;
  readonly host: CreatorHost;
  /** The project that is open in the editor: it can't be deleted. */
  readonly open?: string | null | undefined;
  /** This project is gone. */
  readonly deleted?: ((session: string) => void) | undefined;
  readonly close: () => void;
}

export function Storage(props: StorageProps) {
  return <AroundContext value={{ page: props.page, host: props.host }}><Stored {...props} /></AroundContext>;
}

const FILES: Readonly<Record<string, TextKey>> = {
  original_audio: 'create.file_original_audio', vocal_audio: 'create.file_vocal_audio', original_demucs_vocal: 'create.file_original_demucs_vocal', edited_vocal: 'create.file_edited_vocal',
  patched_vocal: 'create.file_patched_vocal', cleaned_vocal: 'create.file_cleaned_vocal', txt_file: 'create.file_txt_file', midi_file: 'create.file_midi_file',
  summary_file: 'create.file_summary_file',
};
const PURPOSES: Readonly<Record<Purpose, TextKey>> = {
  separate: 'create.model_separate', separate2: 'create.model_separate2', hear: 'create.model_hear', align: 'create.model_align', notes: 'create.model_notes',
  youtube: 'create.model_youtube', rebuilt: 'create.model_rebuilt', spare: 'create.model_spare',
};

interface Asked extends Question {
  readonly job: () => Promise<void>;
}

const sum = (sizes: readonly number[]) => sizes.reduce((total, one) => total + Math.max(0, one), 0);

function Stored(props: StorageProps) {
  const { page: { t, language }, host } = useAround();
  const { busy, problem, run } = createRun();
  const [info, setInfo] = createSignal<StorageInfo | null>(null);
  const [order, setOrder] = createSignal<'new' | 'large'>('new');
  const [asked, setAsked] = createSignal<Asked | null>(null);
  const [told, setTold] = createSignal<string | null>(null);

  const fill = async () => {
    const now = await host.ask(engine => engine.getStorageInfo());
    setInfo(() => now);
  };
  const look = () => run(fill);
  onSettled(() => void look());

  const bytes = (count: number) => size(count, language);
  const nameOf = (project: StoredProject) => (project.artist || project.title ? `${project.artist || '?'} – ${project.title || '?'}` : t('create.project_nameless'));
  const projects = createMemo(() => {
    const all = [...info()?.sessions ?? []];
    // They come newest first
    return order() === 'new' ? all : all.sort((a, b) => b.total_size_bytes - a.total_size_bytes);
  });
  const isWorking = () => projects().some(project => project.queue_active);

  const answer = (yes: boolean) => {
    const now = asked();
    setAsked(null);
    if (!yes || !now) return;
    void run(async () => {
      setTold(null);
      try {
        await now.job();
      } finally {
        // Also when it failed: some of it may be gone
        await fill();
      }
    });
  };
  const askProject = (project: StoredProject) => run(async () => {
    const stays = await staysOf(host.ask, project);
    const freed = t('create.delete_frees', bytes(project.total_size_bytes));
    const work = t('create.delete_work');
    const text = {
      saved: () => [t('create.delete_saved', stays.kind === 'saved' ? stays.folder : ''), ...(stays.kind === 'saved' && stays.isOld ? [t('create.delete_old')] : []), work],
      library: () => [t('create.delete_library'), work],
      onlyHere: () => [t('create.delete_only_here'), work],
      noChart: () => [t('create.delete_no_chart')],
    }[stays.kind]();
    setAsked(() => ({
      title: t('create.delete_project', nameOf(project)), text: [...text, freed], yes: t('create.delete'),
      job: async () => {
        await host.ask(engine => engine.deleteSession(project.id));
        props.deleted?.(project.id);
      },
    }));
  });
  const askModel = (model: StoredModel) => {
    const purpose = purposeOf(model);
    setAsked(() => ({
      title: t('create.delete_model', model.name),
      text: [
        t(purpose === 'spare' ? 'create.delete_model_spare' : purpose === 'rebuilt' ? 'create.delete_model_rebuilt' : 'create.delete_model_again'),
        ...(isShared(model, info()!.data_dir) ? [t('create.delete_model_shared')] : []),
        t('create.delete_frees', bytes(model.size)),
      ],
      yes: t('create.delete'),
      job: () => host.ask(async engine => void await engine.deleteModelCache(model.path)),
    }));
  };
  const clean = async (call: 'cleanupOrphans' | 'cleanupDebugData') => {
    const { deleted, errors } = await host.ask(engine => engine[call]());
    setTold(errors.length ? t('create.cleaned_some', deleted.length, errors.length) : t('create.cleaned', deleted.length));
  };
  const askFiles = (call: 'cleanupOrphans' | 'cleanupDebugData', title: TextKey, about: TextKey, freed: number) => setAsked(() => ({
    title: t(title), text: [t(about), t('create.delete_frees', bytes(freed))], yes: t('create.delete'), job: () => clean(call),
  }));

  return (
    <Dialog title={t('create.storage')} class="ukc-wide ukc-storage" close={() => props.close()}>
      <Problem text={problem()} />
      <Show when={told()}>{text => <p class="small" role="status">{text()}</p>}</Show>
      <Show
        when={info()}
        fallback={(
          <Show when={busy()} fallback={<div class="ukc-row"><button type="button" class="button" onClick={() => void look()}>{t('create.again')}</button></div>}>
            <p class="muted" role="status">{t('create.storage_looking')}</p>
          </Show>
        )}
      >
        {now => (
          <>
            <Part title={t('create.projects')} total={bytes(sum(now().sessions.map(project => project.total_size_bytes)))} about={t('create.projects_about')}>
              <Show when={now().sessions.length} fallback={<p class="muted">{t('create.projects_none')}</p>}>
                <Show when={now().sessions.length > 1}>
                  <Select
                    name={t('create.order')} value={order()} change={value => setOrder(value as 'new' | 'large')}
                    choices={[{ value: 'new', name: t('create.order_new') }, { value: 'large', name: t('create.order_large') }]}
                  />
                </Show>
                <ul class="ukc-stored" data-of="projects">
                  <For each={projects()} keyed={project => project.id}>
                    {project => (
                      <li>
                        <div class="ukc-row">
                          <span class="ukc-two ukc-grow">
                            <span class="ellipsis" title={nameOf(project())}>{nameOf(project())}</span>
                            <span class="small muted">{[
                              moment(project().created_at, language), project().status === 'generated' ? '' : t('create.project_no_chart'),
                              project().id === props.open ? t('create.project_open') : project().queue_active ? t('create.project_queued') : '',
                            ].filter(Boolean).join(' · ')}</span>
                          </span>
                          <span>{bytes(project().total_size_bytes)}</span>
                          <IconButton
                            name={t('create.delete_one', nameOf(project()))} icon="remove" disabled={busy() || project().queue_active || project().id === props.open}
                            onClick={() => void askProject(project())}
                          />
                        </div>
                        <Files name={t('create.files', project().files.length)} files={project().files} />
                        <Files name={t('create.backups', project().backup_files.length, bytes(sum(project().backup_files.map(file => file.size))))} files={project().backup_files} />
                      </li>
                    )}
                  </For>
                </ul>
              </Show>
            </Part>

            <Show when={now().models.length}>
              <Part title={t('create.models')} total={bytes(sum(now().models.map(model => model.size)))} about={t(isWorking() ? 'create.models_busy' : 'create.models_about')}>
                <ul class="ukc-stored" data-of="models">
                  <For each={now().models} keyed={model => model.path}>
                    {model => (
                      <li class="ukc-row">
                        <span class="ukc-two ukc-grow">
                          <span class="ellipsis" title={model().path}>{model().name}</span>
                          <Show when={purposeOf(model())}>{purpose => <span class="small muted">{t(PURPOSES[purpose()])}</span>}</Show>
                        </span>
                        <span>{bytes(model().size)}</span>
                        <IconButton name={t('create.delete_one', model().name)} icon="remove" disabled={busy() || isWorking()} onClick={() => askModel(model())} />
                      </li>
                    )}
                  </For>
                </ul>
              </Part>
            </Show>

            <Part title={t('create.orphans')} total={bytes(now().orphan_size_bytes)} about={t('create.orphans_about')}>
              <Show when={now().orphan_files.length} fallback={<p class="muted">{t('create.nothing_to_delete')}</p>}>
                <Files name={t('create.files', now().orphan_files.length)} files={now().orphan_files} />
                <div class="ukc-row">
                  <button
                    type="button" class="button" data-do="orphans" disabled={busy()}
                    onClick={() => askFiles('cleanupOrphans', 'create.orphans_delete', 'create.orphans_about', now().orphan_size_bytes)}
                  >{t('create.orphans_delete')}</button>
                </div>
              </Show>
            </Part>

            <Show when={now().debug_files.length}>
              <Part title={t('create.debug')} total={bytes(now().debug_size_bytes)} about={t('create.debug_about')}>
                <Files name={t('create.files', now().debug_files.length)} files={now().debug_files} />
                <div class="ukc-row">
                  <button
                    type="button" class="button" data-do="debug" disabled={busy()}
                    onClick={() => askFiles('cleanupDebugData', 'create.debug_delete', 'create.debug_about', now().debug_size_bytes)}
                  >{t('create.debug_delete')}</button>
                </div>
              </Part>
            </Show>

            <Part title={t('create.places')}>
              <For each={[[t('create.place_projects'), now().sessions_dir], [t('create.place_audio'), now().uploads_dir], [t('create.place_charts'), now().downloads_dir]] as const}>
                {([name, path]) => (
                  <div class="ukc-row">
                    <span class="ukc-two ukc-grow"><span>{name}</span><span class="small muted ukc-path">{path}</span></span>
                    <Show when={host.openFolder}>
                      <IconButton name={t('create.open_folder', name)} icon="files" onClick={() => host.openFolder!(path)} />
                    </Show>
                  </div>
                )}
              </For>
            </Part>
          </>
        )}
      </Show>
      <Show when={asked()} keyed>{question => <Confirm question={question} answer={answer} />}</Show>
    </Dialog>
  );
}

function Part(props: { title: string; total?: string; about?: string; children: JSX.Element }) {
  return (
    <section class="card" aria-label={props.title}>
      <div class="ukc-row"><h3 class="ukc-grow">{props.title}</h3><Show when={props.total}><span class="muted">{props.total}</span></Show></div>
      <Show when={props.about}><p class="small muted">{props.about}</p></Show>
      {props.children}
    </section>
  );
}

/** Nothing when there are none. */
function Files(props: { name: string; files: readonly { readonly path: string; readonly size: number; readonly label?: string }[] }) {
  const { page: { t, language } } = useAround();
  return (
    <Show when={props.files.length}>
      <details class="small">
        <summary>{props.name}</summary>
        <ul class="ukc-files">
          <For each={props.files} keyed={file => file.path}>
            {file => (
              <li class="ukc-row">
                <span class="ellipsis ukc-grow" title={file().path}>{FILES[file().label ?? ''] ? `${t(FILES[file().label!]!)}: ${fileName(file().path)}` : fileName(file().path)}</span>
                <span class="muted">{size(file().size, language)}</span>
              </li>
            )}
          </For>
        </ul>
      </details>
    </Show>
  );
}
