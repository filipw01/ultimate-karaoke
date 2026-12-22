import type { JSX } from '@solidjs/web';
import { onSettled } from 'solid-js';

/** Over the window. Escape and a press beside it close it. */
export function Dialog(props: {
  class: string;
  name: string;
  close: () => void;
  /** Where it is only to be read, Enter closes it as well. */
  enterCloses?: boolean;
  children: JSX.Element;
}) {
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
      onKeyDown={event => {
        const down = { ArrowDown: 80, ArrowUp: -80, PageDown: 480, PageUp: -480 }[event.key];
        if (down && !(event.target as Element).closest('select, input')) {
          event.preventDefault();
          dialog.querySelector('.ukd-dialog-body')?.scrollBy({ top: down });
        }
        if (!props.enterCloses || event.key !== 'Enter' || event.repeat || (event.target as Element).closest('button')) return;
        event.preventDefault();
        event.stopPropagation();
        props.close();
      }}
      onPointerDown={event => event.target === event.currentTarget && props.close()}
    >
      {props.children}
    </dialog>
  );
}
