import type { JSX } from '@solidjs/web';
import { Show, onSettled } from 'solid-js';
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
