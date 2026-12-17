/** What the windows are made of, with the classes of the app's controls.css and layout.css. */
import type { JSX } from '@solidjs/web';
import { Icon } from '@uk/editor/icon';
import type { IconName } from '@uk/editor/icon';
import { For, Show, createContext, createSignal, onSettled, useContext } from 'solid-js';
import type { CreatorHost } from '../host.ts';
import type { Page } from '../texts.ts';

export { Icon };
export type { IconName };

export interface Around {
  readonly page: Page;
  readonly host: CreatorHost;
}

export const AroundContext = createContext<Around>();
export const useAround = (): Around => useContext(AroundContext);

/** A window over what is there. The browser keeps the keyboard inside; Escape closes, and a press beside it unless something would be lost. */
export function Dialog(props: { title: string; class?: string; keep?: boolean; close: () => void; children: JSX.Element; foot?: JSX.Element }) {
  const { page } = useAround();
  let dialog!: HTMLDialogElement;
  let title!: HTMLSpanElement;
  onSettled(() => {
    const before = document.activeElement;
    dialog.showModal();
    (dialog.querySelector<HTMLElement>('[data-first]') ?? title).focus();
    return () => {
      dialog.close();
      if (before instanceof HTMLElement && before.isConnected) before.focus({ preventScroll: true });
    };
  });
  return (
    <dialog
      ref={el => (dialog = el)} class={['ukc-dialog', props.class]} aria-label={props.title}
      onCancel={event => {
        event.preventDefault();
        props.close();
      }}
      onPointerDown={event => event.target === event.currentTarget && !props.keep && props.close()}
      // Not for the shortcuts of what is behind
      onKeyDown={event => event.stopPropagation()}
    >
      <div class="head">
        <span class="title ellipsis" tabindex={-1} ref={el => (title = el)}>{props.title}</span>
        <IconButton name={page.t('create.close')} icon="close" large onClick={() => props.close()} />
      </div>
      <div class="ukc-body">{props.children}</div>
      <Show when={props.foot}><div class="ukc-foot">{props.foot}</div></Show>
    </dialog>
  );
}

export interface Question {
  readonly title: string;
  readonly text: readonly string[];
  readonly yes: string;
}

/** Asks before something is lost. Escape is a no. */
export function Confirm(props: { question: Question; answer: (yes: boolean) => void }) {
  const { page } = useAround();
  return (
    <Dialog
      title={props.question.title} class="ukc-narrow" close={() => props.answer(false)}
      foot={(
        <>
          <button type="button" class="button plain" data-first onClick={() => props.answer(false)}>{page.t('create.cancel')}</button>
          <button type="button" class="button stop" onClick={() => props.answer(true)}>{props.question.yes}</button>
        </>
      )}
    >
      <For each={props.question.text}>{text => <p>{text}</p>}</For>
    </Dialog>
  );
}

export function IconButton(props: { name: string; icon: IconName; large?: boolean; disabled?: boolean; onClick: () => void }) {
  return (
    <button type="button" class="icon-button" title={props.name} aria-label={props.name} disabled={!!props.disabled} onClick={() => props.onClick()}>
      <Icon name={props.icon} class={props.large ? '' : 'md'} />
    </button>
  );
}

export interface Choice {
  readonly value: string;
  readonly name: string;
}

export function Select(props: { name: string; value: string; choices: readonly Choice[]; disabled?: boolean; change: (value: string) => void }) {
  return (
    <label class="setting">
      <span>{props.name}</span>
      <select class="ukc-select" value={props.value} disabled={!!props.disabled} onChange={event => props.change(event.currentTarget.value)}>
        <For each={props.choices} keyed={choice => choice.value}>
          {choice => <option value={choice().value} selected={choice().value === props.value}>{choice().name}</option>}
        </For>
      </select>
    </label>
  );
}

/** What went wrong, as it is told to a screen reader too. */
export const Problem = (props: { text: string | null }) => <Show when={props.text}>{text => <p class="small ukc-bad" role="alert">{text()}</p>}</Show>;

/** One thing at a time: whether it runs, and why the last one failed. */
export function createRun() {
  const { host } = useAround();
  const [busy, setBusy] = createSignal(false);
  const [problem, setProblem] = createSignal<string | null>(null);
  return {
    busy, problem, setProblem,
    /** undefined when it failed, or when something runs already. */
    async run<T>(work: () => Promise<T>): Promise<T | undefined> {
      if (busy()) return undefined;
      setBusy(true);
      setProblem(null);
      try {
        return await work();
      } catch (error) {
        setProblem(host.reason(error));
        return undefined;
      } finally {
        setBusy(false);
      }
    },
  };
}

/** The system's window to choose a file. */
export function FileButton(props: { label: string; accept: string; disabled?: boolean; chosen: (file: File) => void }) {
  let input!: HTMLInputElement;
  return (
    <>
      <button type="button" class="button" disabled={!!props.disabled} onClick={() => input.click()}>{props.label}</button>
      <input
        ref={el => (input = el)} type="file" hidden accept={props.accept} aria-label={props.label}
        onChange={event => {
          const file = event.currentTarget.files?.[0];
          event.currentTarget.value = '';
          if (file) props.chosen(file);
        }}
      />
    </>
  );
}
