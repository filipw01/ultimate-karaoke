import type { JSX } from '@solidjs/web';
import { Show, createSignal, onSettled } from 'solid-js';
import { useEditor } from './context.ts';
import { Icon } from './icon.tsx';
import type { IconName } from './icon.tsx';

/** A button with a menu under it. Up and down go through it; Escape, a press elsewhere and whoever calls `close` end it. */
export function Popup(props: { name: string; icon: IconName; children: (close: () => void) => JSX.Element }) {
  const { focusCanvas } = useEditor();
  const [open, setOpen] = createSignal(false);
  let box!: HTMLSpanElement;
  const close = () => void setOpen(false);
  onSettled(() => {
    const away = (event: PointerEvent) => event.target instanceof Node && !box.contains(event.target) && close();
    addEventListener('pointerdown', away, true);
    return () => removeEventListener('pointerdown', away, true);
  });
  const go = (by: 1 | -1) => {
    const entries = [...box.querySelectorAll<HTMLElement>('[role="menuitem"]:not(:disabled), input')];
    const at = entries.indexOf(document.activeElement as HTMLElement);
    entries[(at < 0 && by < 0 ? entries.length - 1 : at + by + entries.length) % entries.length]?.focus();
  };
  return (
    <span
      class="uke-popup" ref={el => (box = el)}
      onKeyDown={event => {
        if (!open()) return;
        // The editor has keys of its own for these
        event.stopPropagation();
        if (event.key === 'Tab') return close();
        if (!['Escape', 'ArrowDown', 'ArrowUp'].includes(event.key)) return;
        event.preventDefault();
        if (event.key !== 'Escape') return go(event.key === 'ArrowDown' ? 1 : -1);
        close();
        focusCanvas();
      }}
    >
      <button
        type="button" class="uke-tool" title={props.name} aria-label={props.name} aria-haspopup="menu" aria-expanded={open() ? 'true' : 'false'}
        onClick={() => setOpen(!open())}
      >
        <Icon name={props.icon} class="md" />
      </button>
      <Show when={open()}><Sheet>{props.children(close)}</Sheet></Show>
    </span>
  );
}

function Sheet(props: { children: JSX.Element }) {
  let box!: HTMLDivElement;
  onSettled(() => box.querySelector<HTMLElement>('[role="menuitem"]:not(:disabled)')?.focus());
  return <div class="menu uke-menu" role="menu" ref={el => (box = el)}>{props.children}</div>;
}
