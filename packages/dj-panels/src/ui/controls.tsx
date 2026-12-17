/** Buttons and lists with the classes of the app's controls.css. */
import type { JSX } from '@solidjs/web';
import { For, Show, createSignal, createUniqueId, flush, onSettled } from 'solid-js';
import { usePage } from './context.ts';
import { Icon } from './icon.tsx';
import type { IconName } from './icon.tsx';

/** `on`: it switches something, and that is on. */
export function IconButton(props: { icon: IconName; name: string; class?: string; large?: boolean; on?: boolean; disabled?: boolean; onClick: () => void }) {
  const { tip } = usePage();
  return (
    <button
      type="button" class={['icon-button', props.class]} title={tip(props.name)} aria-label={props.name} disabled={!!props.disabled}
      aria-pressed={props.on === undefined ? undefined : props.on ? 'true' : 'false'} onClick={() => props.onClick()}
    >
      <Icon name={props.icon} class={props.large ? '' : 'md'} />
    </button>
  );
}

export function Switch(props: { on: boolean; name: string; disabled?: boolean; change: (on: boolean) => void }) {
  return (
    <button
      type="button" role="switch" class="toggle" aria-checked={props.on ? 'true' : 'false'} aria-label={props.name} disabled={!!props.disabled}
      onClick={() => props.change(!props.on)}
    />
  );
}

/** Below the box, or above it where there is more room: not cut off by what the box is in. */
function placeAt(box: HTMLElement, list: HTMLElement, longest: number): void {
  const { left, width, top, bottom } = box.getBoundingClientRect();
  const below = innerHeight - bottom - 12;
  const up = below < Math.min(list.scrollHeight, 260) && top > below;
  const x = Math.max(8, Math.min(left, innerWidth - list.offsetWidth - 8));
  Object.assign(list.style, {
    minWidth: `${width}px`,
    maxHeight: `${Math.min(longest, up ? top - 12 : below)}px`,
    top: up ? 'auto' : `${bottom + 4}px`,
    bottom: up ? `${innerHeight - top + 4}px` : 'auto',
    left: `${x}px`,
  });
  // Inside something with a `transform` it is placed from there, not from the window
  const at = list.getBoundingClientRect();
  list.style.translate = `${x - at.left}px ${up ? top - 4 - at.bottom : bottom + 4 - at.top}px`;
}

/** Closes what is open when something else is pressed, or when what is behind it moves: it would stay where it was. */
function closeElsewhere(box: () => HTMLElement, close: () => void): void {
  onSettled(() => {
    const away = (event: Event) => {
      if (!box().contains(event.target as Node)) close();
    };
    window.addEventListener('pointerdown', away);
    window.addEventListener('scroll', away, true);
    window.addEventListener('resize', close);
    return () => {
      window.removeEventListener('pointerdown', away);
      window.removeEventListener('scroll', away, true);
      window.removeEventListener('resize', close);
    };
  });
}

/** The arrow keys, Home and End move the focus; Escape and Tab close. They do not reach the shortcuts behind. */
function listKeys(event: KeyboardEvent & { currentTarget: HTMLElement }, close: () => void): void {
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
}

/** A button that opens a menu or a few settings. */
export function Popup(props: { name: string; label: JSX.Element; class?: string; role: 'menu' | 'dialog'; children: (close: () => void) => JSX.Element }) {
  const { tip } = usePage();
  const [open, setOpen] = createSignal(false);
  let box!: HTMLDivElement;
  let button!: HTMLButtonElement;
  const close = () => {
    setOpen(false);
    button.focus({ preventScroll: true });
  };
  const show = () => {
    setOpen(true);
    flush();
    const menu = box.querySelector<HTMLElement>('.menu')!;
    placeAt(box, menu, 480);
    (menu.querySelector<HTMLElement>('[role="menuitemradio"][aria-checked="true"]') ?? menu.querySelector<HTMLElement>('button:not(:disabled), input'))?.focus();
  };
  closeElsewhere(() => box, () => setOpen(false));
  return (
    <div class="ukd-popup" ref={el => (box = el)}>
      <button
        type="button" class={['icon-button', props.class]} title={tip(props.name)} aria-label={props.name} aria-haspopup={props.role} aria-expanded={open() ? 'true' : 'false'}
        ref={el => (button = el)} onClick={() => (open() ? close() : show())}
      >
        {props.label}
      </button>
      <Show when={open()}>
        <div
          class="menu" role={props.role} aria-label={props.name}
          onKeyDown={event => {
            if (props.role === 'menu') return listKeys(event, close);
            event.stopPropagation();
            if (event.key === 'Escape') close();
          }}
        >
          {props.children(close)}
        </div>
      </Show>
    </div>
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
  /** Below it in the list, smaller. */
  readonly note?: string | null;
  readonly disabled?: boolean;
}

/** A choice from a list, as the app's own. One that cannot be chosen now is greyed and says why in its label. */
export function Dropdown(props: { name: string; options: readonly Choice[]; value: string; disabled?: boolean; tip?: string; change: (value: string) => void }) {
  const { tip } = usePage();
  const [open, setOpen] = createSignal(false);
  const id = createUniqueId();
  let box!: HTMLDivElement;

  const show = () => {
    setOpen(true);
    flush();
    placeAt(box, box.querySelector<HTMLElement>('.list')!, 480);
    const current = box.querySelector<HTMLElement>('[aria-selected="true"]') ?? box.querySelector<HTMLElement>('.list button:not(:disabled)');
    current?.focus();
    current?.scrollIntoView({ block: 'nearest' });
  };
  const close = () => {
    setOpen(false);
    box.querySelector('button')?.focus({ preventScroll: true });
  };
  closeElsewhere(() => box, () => setOpen(false));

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
        <div class="list" role="listbox" id={id} aria-label={props.name} onKeyDown={event => listKeys(event, close)}>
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
                <span>
                  {option().label}
                  <Show when={option().note}>{note => <small class="ukd-choice-note muted">{note()}</small>}</Show>
                </span>
              </button>
            )}
          </For>
        </div>
      </Show>
    </div>
  );
}
