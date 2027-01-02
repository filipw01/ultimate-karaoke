import type { JSX } from '@solidjs/web';
import { Show, children, createEffect, onSettled } from 'solid-js';
import { keyLabel } from '../help.ts';
import { useEditor } from './context.ts';
import { Icon } from './icon.tsx';
import type { IconName } from './icon.tsx';
import { Toast } from './toast.tsx';

/** A button of the toolbar. `keys`: its shortcut, told with the name. */
export function Tool(props: {
  name: string; icon?: IconName; label?: JSX.Element; keys?: string; on?: boolean; disabled?: boolean; class?: string; onClick: () => void;
}) {
  const { t, mac } = useEditor();
  const tip = () => (props.keys ? `${props.name} (${keyLabel(props.keys, t, mac)})` : props.name);
  return (
    <button
      type="button"
      class={['uke-tool', props.class]}
      title={tip()}
      aria-label={props.name}
      aria-pressed={props.on === undefined ? undefined : props.on ? 'true' : 'false'}
      aria-disabled={props.disabled ? 'true' : undefined}
      onClick={() => props.onClick()}
    >
      <Show when={props.icon}>{icon => <Icon name={icon()} class="md" />}</Show>
      {props.label}
    </button>
  );
}

/** A switch beside the notes, with its name. `waits`: what it is still waiting for, said under the name. `children`: what else belongs to it. */
export function NamedTool(props: {
  name: string; label?: string; icon: IconName; keys?: string; on: boolean; waits?: string | false; onClick: () => void; children?: JSX.Element;
}) {
  const { t, mac } = useEditor();
  const keys = () => props.keys && keyLabel(props.keys, t, mac);
  const more = children(() => props.children);
  return (
    <div class={['uke-named', { on: props.on }]}>
      <button
        type="button" title={keys() ? `${props.name} (${keys()})` : props.name} aria-label={props.name} aria-pressed={props.on ? 'true' : 'false'}
        aria-busy={props.waits ? 'true' : undefined} onClick={() => props.onClick()}
      >
        <Show when={props.waits} fallback={<Icon name={props.icon} class="md" />}><i class="uke-spinner" /></Show>
        <span class="uke-named-text">
          <span class="ellipsis">{props.label ?? props.name}</span>
          <Show when={props.waits}>{waits => <small class="ellipsis" role="status">{waits()}</small>}</Show>
        </span>
        <Show when={keys() && !more()}><kbd>{keys()}</kbd></Show>
      </button>
      {more()}
    </div>
  );
}

/**
 * A value to type: kept with Enter or when the field is left, Escape takes it back. What is refused shows as it was. `onStep`: the
 * arrow keys and two buttons go up and down.
 */
export function Field(props: {
  name: string; value: string; hint?: string; placeholder?: string; onType: (text: string) => void | Promise<unknown>; onStep?: (by: 1 | -1) => void;
}) {
  const { focusCanvas } = useEditor();
  let field!: HTMLInputElement;
  const show = (value: string) => {
    field.value = value;
  };
  createEffect(() => props.value, show);
  const keep = async () => {
    const text = field.value;
    if (text === props.value) return;
    await props.onType(text);
    if (field.value === text) show(props.value);
  };
  return (
    <span class="uke-typed">
      <input
        ref={el => (field = el)} type="text" class="text" autocomplete="off" spellcheck={false} aria-label={props.name} title={props.hint}
        placeholder={props.placeholder} onChange={() => void keep()}
        onKeyDown={event => {
          const by = { ArrowUp: 1, ArrowDown: -1 }[event.key] as 1 | -1 | undefined;
          if (by && props.onStep) {
            event.preventDefault();
            void keep().then(() => props.onStep?.(by));
          }
          if (event.key === 'Escape') show(props.value);
          if (event.key === 'Escape' || event.key === 'Enter') focusCanvas();
        }}
      />
      <Show when={props.onStep}>
        {/* Not with Tab: the field has the arrow keys */}
        <button type="button" tabindex={-1} aria-label={`${props.name} −1`} onClick={() => props.onStep?.(-1)}>−</button>
        <button type="button" tabindex={-1} aria-label={`${props.name} +1`} onClick={() => props.onStep?.(1)}>+</button>
      </Show>
    </span>
  );
}

export function Slider(props: {
  name: string; icon?: IconName; min: number; max: number; step: number; value: number; onInput: (value: number) => void;
}) {
  return (
    <label class="uke-slider" title={props.name}>
      <Show when={props.icon}>{icon => <Icon name={icon()} class="md" />}</Show>
      <input
        type="range"
        aria-label={props.name}
        min={props.min}
        max={props.max}
        step={props.step}
        value={props.value}
        onInput={event => props.onInput(event.currentTarget.valueAsNumber)}
      />
    </label>
  );
}

/** A window over the editor. The browser keeps the keyboard inside; Escape and a press beside it close, with `keep` only Escape. */
export function Dialog(props: {
  title: string; class?: string; keep?: boolean; close: () => void; children: JSX.Element;
  /** Between the title and what scrolls. */
  above?: JSX.Element;
}) {
  const { t, focusCanvas } = useEditor();
  let dialog!: HTMLDialogElement;
  let title!: HTMLSpanElement;
  onSettled(() => {
    dialog.showModal();
    // A field that wants the keyboard; else not the close button, with its ring
    (dialog.querySelector<HTMLElement>('[data-first]') ?? title).focus();
    return () => {
      dialog.close();
      focusCanvas();
    };
  });
  return (
    <dialog
      ref={el => (dialog = el)}
      class={['uke-dialog', props.class]}
      aria-label={props.title}
      onCancel={event => {
        event.preventDefault();
        props.close();
      }}
      onPointerDown={event => event.target === event.currentTarget && !props.keep && props.close()}
    >
      <div class="head">
        <span class="title ellipsis" tabindex={-1} ref={el => (title = el)}>{props.title}</span>
        <button type="button" class="icon-button" title={t('editor.close')} aria-label={t('editor.close')} onClick={() => props.close()}>
          <Icon name="close" />
        </button>
      </div>
      {props.above}
      <div class="uke-dialog-body">{props.children}</div>
      <Toast />
    </dialog>
  );
}
