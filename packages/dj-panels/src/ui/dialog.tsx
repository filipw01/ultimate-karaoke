import type { JSX } from '@solidjs/web';
import { onSettled } from 'solid-js';

/** Over the DJ's window. Escape and a press beside it close it. */
export function Dialog(props: { class: string; name: string; close: () => void; children: JSX.Element }) {
  let dialog!: HTMLDialogElement;
  onSettled(() => {
    dialog.showModal();
    // Else the first button would have the focus, with its ring
    dialog.querySelector<HTMLElement>('.title')?.focus();
    return () => dialog.close();
  });
  return (
    <dialog
      class={['ukd-dialog', props.class]} aria-label={props.name} ref={el => (dialog = el)}
      onCancel={event => {
        event.preventDefault();
        props.close();
      }}
      onPointerDown={event => event.target === event.currentTarget && props.close()}
    >
      {props.children}
    </dialog>
  );
}
