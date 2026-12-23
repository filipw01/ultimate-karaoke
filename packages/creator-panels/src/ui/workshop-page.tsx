/** The Workshop as a page of the TV (docs/ui/tv-workshop-list.html). The app owns the queue, its texts and what the buttons do. */
import type { JSX } from '@solidjs/web';
import { For, Show } from 'solid-js';
import { Icon } from './parts.tsx';
import type { IconName } from './parts.tsx';

export interface PageAction {
  /** What the button is for, as `data-do`. */
  id: string;
  label: string;
  icon?: IconName;
  /** Only the icon is seen; the label is read out. */
  round?: boolean;
  tip?: string;
  disabled?: boolean;
  /** The white one: what one would most likely do. */
  primary?: boolean;
  run(): void;
}
export interface PageJob {
  id: string;
  name: string;
  detail: string;
  /** `bad`: it needs somebody. `wait`: it goes on by itself, later. */
  tone?: 'bad' | 'wait';
  /** The address of its picture. */
  cover?: string;
  /** Short, beside it: the time left. */
  tag?: string;
  /** Zero-based step and percent within it. Null percent: not known. */
  progress?: { step: number; count: number; percent: number | null };
  actions: readonly PageAction[];
}
export interface PageGroup {
  kind: 'running' | 'attention' | 'queued' | 'done';
  title: string;
  /** In place of songs, or above them. */
  notice?: string;
  jobs: readonly PageJob[];
  actions: readonly PageAction[];
}
export interface PageLine {
  id: string;
  title: string;
  about?: string;
  state?: 'good' | 'busy' | 'bad' | 'off';
  actions: readonly PageAction[];
}
export interface WorkshopPageProps {
  title: string;
  /** Its cards are light; what lies around them stays dark. */
  light?: boolean;
  groups: readonly PageGroup[];
  make: { title: string; about: string; actions: readonly PageAction[] };
  lines: readonly PageLine[];
  /** In the right half instead of `make` and `lines`: a song that is being fixed. */
  beside?: JSX.Element;
  /** For the `ref` of the list, which scrolls. */
  list?: (list: HTMLElement) => void;
}

function Actions(props: { items: readonly PageAction[] }) {
  return (
    <Show when={props.items.length}>
      <div class="ukc-acts">
        <For each={props.items} keyed={action => action.id}>
          {action => (
            <button
              type="button" class={['ukc-pill', { on: !!action().primary, 'ukc-round': !!action().round }]} data-do={action().id} disabled={!!action().disabled}
              title={action().tip ?? (action().round ? action().label : undefined)} aria-label={action().round ? action().label : undefined} onClick={() => action().run()}
            >
              <Show when={action().icon}>{icon => <Icon name={icon()} />}</Show>
              <Show when={!action().round}>{action().label}</Show>
            </button>
          )}
        </For>
      </div>
    </Show>
  );
}

function Job(props: { job: PageJob }) {
  return (
    <li class="ukc-line" data-job={props.job.id}>
      <span class="ukc-cover" style={props.job.cover ? { 'background-image': `url(${JSON.stringify(props.job.cover)})` } : {}} />
      <div class="ukc-about">
        <b><bdi>{props.job.name}</bdi></b>
        <span class={['ukc-detail', props.job.tone]}>{props.job.detail}</span>
        <Show when={props.job.progress}>
          {progress => (
            <span
              class="ukc-bar" role="progressbar" aria-label={props.job.name} aria-valuetext={props.job.detail} aria-valuemin={0} aria-valuemax={progress().count}
              aria-valuenow={progress().percent === null ? undefined : progress().step + progress().percent! / 100}
            >
              <For each={Array.from({ length: progress().count }, (_, i) => i)}>
                {i => (
                  <i class={{ done: i < progress().step, now: i === progress().step }} style={{ '--percent': `${progress().percent ?? 50}%` }} />
                )}
              </For>
            </span>
          )}
        </Show>
      </div>
      <Show when={props.job.tag}>{tag => <span class="ukc-tag">{tag()}</span>}</Show>
      <Actions items={props.job.actions} />
    </li>
  );
}

export function WorkshopPage(props: WorkshopPageProps) {
  return (
    <section class={['ukc-page', { 'ukc-light': !!props.light }]} aria-label={props.title}>
      <div class="ukc-card ukc-jobs">
        <div class="ukc-scroll" ref={el => props.list?.(el)}>
          <For each={props.groups} keyed={group => group.kind}>
            {group => (
              <section data-jobs={group().kind}>
                <header>
                  <h2>{group().title}</h2>
                  <Actions items={group().actions} />
                </header>
                <Show when={group().notice}>{notice => <p class="ukc-detail">{notice()}</p>}</Show>
                <ul>
                  <For each={group().jobs} keyed={job => job.id}>{job => <Job job={job()} />}</For>
                </ul>
              </section>
            )}
          </For>
        </div>
      </div>
      <div class="ukc-side">
        <Show when={!props.beside} fallback={<div class="ukc-card ukc-beside">{props.beside}</div>}>
          <section class="ukc-card ukc-make">
            <h2>{props.make.title}</h2>
            <Actions items={props.make.actions} />
            <p class="ukc-detail">{props.make.about}</p>
          </section>
          <ul class="ukc-card ukc-lines">
            <For each={props.lines} keyed={line => line.id}>
              {line => (
                <li class="ukc-line" data-line={line().id}>
                  <div class="ukc-about">
                    <b>{line().title}</b>
                    <Show when={line().about}>
                      {about => (
                        <span class="ukc-detail">
                          <Show when={line().state}>{state => <i class={['ukc-dot', state()]} />}</Show>
                          {about()}
                        </span>
                      )}
                    </Show>
                  </div>
                  <Actions items={line().actions} />
                </li>
              )}
            </For>
          </ul>
        </Show>
      </div>
    </section>
  );
}
