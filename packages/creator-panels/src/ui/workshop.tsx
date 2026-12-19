/** The app owns the queue, its localized state and commands. This view only lays them out. */
import type { JSX } from '@solidjs/web';
import { For, Show } from 'solid-js';

export interface WorkshopAction {
  label: string;
  tip?: string;
  disabled?: boolean;
  primary?: boolean;
  run(): void;
}
export interface WorkshopJob {
  id: string;
  name: string;
  detail: string;
  tag?: string;
  /** Zero-based step and percent within it. Null percent means indeterminate. */
  progress?: { step: number; count: number; percent: number | null };
  select(): void;
  actions: readonly WorkshopAction[];
}
export interface WorkshopGroup {
  kind: 'running' | 'queued' | 'attention' | 'done';
  title: string;
  actions: readonly WorkshopAction[];
  jobs: readonly WorkshopJob[];
  notice?: JSX.Element;
}
export interface WorkshopProps {
  title: string;
  groups: readonly WorkshopGroup[];
  add: readonly WorkshopAction[];
  /** Engine state, setup and per-song options remain under the host's control. */
  settings: JSX.Element;
  children?: JSX.Element;
}

function Actions(p: { items: readonly WorkshopAction[] }) {
  return <div class="ukc-actions"><For each={p.items} keyed={false}>{action =>
    <button type="button" class={['button', { go: action().primary }]} disabled={!!action().disabled}
      title={action().tip} onClick={() => action().run()}>{action().label}</button>
  }</For></div>;
}

function Job(p: { job: WorkshopJob }) {
  return <div class="ukc-job">
    <button class="ukc-select-job" type="button" onClick={() => p.job.select()}>
      <bdi>{p.job.name}</bdi>
      <small>{p.job.detail}</small>
      <Show when={p.job.progress}>{progress =>
        <span class="ukc-steps" role="progressbar" aria-label={p.job.detail} aria-valuemin={0} aria-valuemax={progress().count}
          aria-valuenow={progress().percent === null ? undefined : progress().step + progress().percent! / 100}>
          <For each={Array.from({ length: progress().count }, (_, i) => i)}>{i =>
            <i class={{ complete: i < progress().step, current: i === progress().step }}
              style={{ '--percent': (progress().percent ?? 0) + '%' }} />
          }</For>
        </span>
      }</Show>
    </button>
    <Show when={p.job.tag}>{tag => <strong>{tag()}</strong>}</Show>
    <Actions items={p.job.actions} />
  </div>;
}

export function Workshop(p: WorkshopProps) {
  return <section class="ukc-workshop" aria-label={p.title}>
    <h1>{p.title}</h1>
    <div class="ukc-queue">
      <For each={p.groups} keyed={group => group.kind}>{group =>
        <section data-jobs={group().kind}>
          <header><h2>{group().title}</h2><Actions items={group().actions} /></header>
          {group().notice}
          <For each={group().jobs} keyed={job => job.id}>{job => <Job job={job()} />}</For>
        </section>
      }</For>
      <Actions items={p.add} />
    </div>
    <aside>{p.settings}</aside>
    {p.children}
  </section>;
}
