/** Buttons and lists with the classes of the app's controls.css. */
import type { JSX } from '@solidjs/web';
import { For, Show, createSignal, createUniqueId, flush, onSettled } from 'solid-js';
import { usePage } from './context.ts';
import { Icon } from './icon.tsx';
import type { IconName } from './icon.tsx';

export function IconButton(props: { icon: IconName; name: string; class?: string; onClick: () => void }) {
  const { tip } = usePage();
  return (
    <button type="button" class={['icon-button', props.class]} title={tip(props.name)} aria-label={props.name} onClick={() => props.onClick()}>
      <Icon name={props.icon} class="md" />
    </button>
  );
}

/** Green starts it, red ends it. A disabled one still says why when the mouse is on it. */
export function StartStop(props: {
  on: boolean; start: JSX.Element; stop: JSX.Element; icon: IconName; stopIcon?: IconName; tip?: string | undefined; disabled?: boolean; large?: boolean; onClick: () => void;
}) {
  const { tip } = usePage();
  return (
    <span title={tip(props.tip)}>
      <button type="button" class={['button', { 'ukd-small': !props.large }, props.on ? 'stop' : 'go']} disabled={!!props.disabled} onClick={() => props.onClick()}>
        <Icon name={props.on ? props.stopIcon ?? props.icon : props.icon} class={props.large ? 'md' : 'sm'} />
        {props.on ? props.stop : props.start}
      </button>
    </span>
  );
}

export interface Choice {
  readonly value: string;
  readonly label: string;
  readonly disabled?: boolean;
}

/** A choice from a list, as the app's own. One that cannot be chosen now is greyed and says why in its label. */
export function Dropdown(props: { name: string; options: readonly Choice[]; value: string; disabled?: boolean; tip?: string; change: (value: string) => void }) {
  const { tip } = usePage();
  const [open, setOpen] = createSignal(false);
  const id = createUniqueId();
  let box!: HTMLDivElement;

  /** Below the box, or above it where there is more room: not cut off by what the box is in. */
  const place = () => {
    const list = box.querySelector<HTMLElement>('.list');
    if (!list) return;
    const { left, width, top, bottom } = box.getBoundingClientRect();
    const below = innerHeight - bottom - 12;
    const up = below < Math.min(list.scrollHeight, 260) && top > below;
    Object.assign(list.style, {
      minWidth: `${width}px`,
      maxHeight: `${Math.min(480, up ? top - 12 : below)}px`,
      top: up ? 'auto' : `${bottom + 4}px`,
      bottom: up ? `${innerHeight - top + 4}px` : 'auto',
      left: `${Math.max(8, Math.min(left, innerWidth - list.offsetWidth - 8))}px`,
    });
  };
  const show = () => {
    setOpen(true);
    flush();
    place();
    const current = box.querySelector<HTMLElement>('[aria-selected="true"]') ?? box.querySelector<HTMLElement>('.list button:not(:disabled)');
    current?.focus();
    current?.scrollIntoView({ block: 'nearest' });
  };
  const close = () => {
    setOpen(false);
    box.querySelector('button')?.focus({ preventScroll: true });
  };
  const keys = (event: KeyboardEvent & { currentTarget: HTMLElement }) => {
    const items = [...event.currentTarget.querySelectorAll<HTMLElement>('button:not(:disabled)')];
    const now = items.indexOf(document.activeElement as HTMLElement);
    const go = (index: number) => items[Math.min(items.length - 1, Math.max(0, index))]?.focus();
    event.stopPropagation();
    if (event.key === 'ArrowDown') go(now + 1);
    else if (event.key === 'ArrowUp') go(now - 1);
    else if (event.key === 'Home') go(0);
    else if (event.key === 'End') go(items.length - 1);
    else if (event.key === 'Escape' || event.key === 'Tab') close();
    else return;
    event.preventDefault();
  };
  onSettled(() => {
    // Elsewhere, or what is behind the open list moves: the list would stay where it was
    const away = (event: Event) => {
      if (!box.contains(event.target as Node)) setOpen(false);
    };
    window.addEventListener('pointerdown', away);
    window.addEventListener('scroll', away, true);
    return () => {
      window.removeEventListener('pointerdown', away);
      window.removeEventListener('scroll', away, true);
    };
  });

  return (
    <div class="dropdown ukd-grow" title={tip(props.tip)} ref={el => (box = el)}>
      <button
        type="button" aria-label={props.name} aria-haspopup="listbox" aria-expanded={open() ? 'true' : 'false'} aria-controls={id} disabled={!!props.disabled}
        onClick={() => (open() ? close() : show())}
      >
        <span class="ellipsis">{props.options.find(option => option.value === props.value)?.label}</span>
        <Icon name="down" class="md" />
      </button>
      <Show when={open() && !props.disabled}>
        <div class="list" role="listbox" id={id} aria-label={props.name} onKeyDown={keys}>
          <For each={props.options} keyed={false}>
            {option => (
              <button
                type="button" role="option" aria-selected={option().value === props.value ? 'true' : 'false'} disabled={!!option().disabled}
                onClick={() => {
                  const { value } = option();
                  close();
                  if (value !== props.value) props.change(value);
                }}
              >
                {option().label}
              </button>
            )}
          </For>
        </div>
      </Show>
    </div>
  );
}
