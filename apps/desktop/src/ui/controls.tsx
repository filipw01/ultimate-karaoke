import { For, Show, createSignal, createUniqueId, flush, onSettled } from "solid-js";
import { tip } from "../app-state";
import type { Option } from "../library/filters";
import { number } from "../texts";
import { Icon } from "./icon";

export function Toggle(props: { on: boolean; label: string; tip?: string | undefined; change: (on: boolean) => void }) {
  return (
    <button
      type="button"
      role="switch"
      class="toggle"
      aria-checked={props.on ? "true" : "false"}
      aria-label={props.label}
      title={props.tip}
      onClick={() => props.change(!props.on)}
    />
  );
}

/** Keeps the arrow keys, Enter and Escape of an open list from the shortcuts behind it, and moves the focus in it. */
export function listKeys(event: KeyboardEvent & { currentTarget: HTMLElement }, close: () => void) {
  const items = [...event.currentTarget.querySelectorAll<HTMLElement>("button:not(:disabled)")];
  const at = items.indexOf(document.activeElement as HTMLElement);
  const go = (index: number) => items[Math.min(items.length - 1, Math.max(0, index))]?.focus();
  event.stopPropagation();
  if (event.key === "ArrowDown") go(at + 1);
  else if (event.key === "ArrowUp") go(at - 1);
  else if (event.key === "Home") go(0);
  else if (event.key === "End") go(items.length - 1);
  else if (event.key === "Escape" || event.key === "Tab") close();
  // A letter jumps to the next entry that begins with it: languages are many
  else if (event.key.length === 1 && event.key !== " ") {
    const letter = event.key.toLowerCase();
    const next = [...items.slice(at + 1), ...items.slice(0, at + 1)].find((i) => i.textContent.trim().toLowerCase().startsWith(letter));
    next?.focus();
    next?.scrollIntoView({ block: "nearest" });
  } else return;
  event.preventDefault();
}

/** A choice from a list. The closed box shows only the name; the counts are for choosing. */
export function Dropdown(props: {
  options: readonly Option[];
  value: string;
  change: (value: string) => void;
  tip?: string | undefined;
  width: string;
  /** "" is no choice: then the box is drawn as set when it has another value. */
  isFilter?: boolean;
}) {
  const [open, setOpen] = createSignal(false);
  const id = createUniqueId();
  let box!: HTMLDivElement;
  const chosen = () => props.options.find((option) => option.value === props.value) ?? props.options[0];

  /** Below the box, or above it where there is more room: not cut off by what the box is in. */
  const place = () => {
    const list = box.querySelector<HTMLElement>(".list");
    if (!list) return;
    const { left, width, top, bottom } = box.getBoundingClientRect();
    const below = innerHeight - bottom - 12;
    const up = below < Math.min(list.scrollHeight, 260) && top > below;
    Object.assign(list.style, {
      minWidth: `${width}px`,
      maxHeight: `${Math.min(480, up ? top - 12 : below)}px`,
      top: up ? "auto" : `${bottom + 4}px`,
      bottom: up ? `${innerHeight - top + 4}px` : "auto",
      left: `${Math.min(left, innerWidth - list.offsetWidth - 8)}px`,
    });
  };
  const show = () => {
    setOpen(true);
    flush();
    place();
    const current = box.querySelector<HTMLElement>('[aria-selected="true"]') ?? box.querySelector<HTMLElement>(".list button");
    current?.focus();
    current?.scrollIntoView({ block: "nearest" });
  };
  const close = () => {
    setOpen(false);
    box.querySelector("button")?.focus({ preventScroll: true });
  };
  onSettled(() => {
    const outside = (event: PointerEvent) => {
      if (!box.contains(event.target as Node)) setOpen(false);
    };
    // What is behind the open list moves: the list would stay where it was
    const scrolled = (event: Event) => {
      if (!box.contains(event.target as Node)) setOpen(false);
    };
    window.addEventListener("pointerdown", outside);
    window.addEventListener("scroll", scrolled, true);
    return () => {
      window.removeEventListener("pointerdown", outside);
      window.removeEventListener("scroll", scrolled, true);
    };
  });

  return (
    <div class={["dropdown", { set: !!props.isFilter && props.value !== "" }]} style={{ width: props.width }} ref={(el) => (box = el)}>
      <button
        type="button"
        aria-haspopup="listbox"
        aria-expanded={open() ? "true" : "false"}
        aria-controls={id}
        title={tip(props.tip)}
        onClick={() => (open() ? close() : show())}
      >
        <span class="ellipsis">{chosen()?.label}</span>
        <Icon name="arrowDown" class="md" />
      </button>
      <Show when={open()}>
        <div class="list" role="listbox" id={id} onKeyDown={(event) => listKeys(event, close)}>
          <For each={props.options} keyed={false}>
            {(option) => (
              <button
                type="button"
                role="option"
                aria-selected={option().value === props.value ? "true" : "false"}
                style={{ opacity: option().opacity }}
                onClick={() => {
                  const { value } = option();
                  close();
                  props.change(value);
                }}
              >
                {option().label}
                {option().count === undefined ? "" : ` (${number(option().count!)})`}
              </button>
            )}
          </For>
        </div>
      </Show>
    </div>
  );
}
