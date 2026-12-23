/** The small parts every page is made of: a box with a title, a choice of a few, a switch, a microphone's badge, the colour and mark pickers. */
import type { JSX } from '@solidjs/web';
import { For, Show } from 'solid-js';
import { MIC_COLORS, MIC_MARKS } from '../settings-host.ts';
import type { MicColor, MicMark } from '../settings-host.ts';
import { COLOR_NAMES, MARK_NAMES } from '../names.ts';
import { usePage } from './context.tsx';

export function Box(props: { title: string; class?: string; plain?: boolean; children: JSX.Element }) {
  return (
    <section class={['uks-box', props.class]} aria-label={props.title}>
      <Show when={!props.plain}><h4>{props.title}</h4></Show>
      {props.children}
    </section>
  );
}

/** A choice of a few, all in sight. `value` null: none is on (the microphones differ). */
export function Segmented<T extends string>(props: {
  name: string; options: readonly { readonly value: T; readonly label: string; readonly disabled?: boolean }[]; value: T | null; disabled?: boolean; change: (value: T) => void;
}) {
  return (
    <div class="uks-seg" role="radiogroup" aria-label={props.name}>
      <For each={props.options} keyed={false}>
        {option => (
          <button
            type="button" role="radio" aria-checked={option().value === props.value ? 'true' : 'false'} disabled={!!props.disabled || !!option().disabled}
            onClick={() => option().value !== props.value && props.change(option().value)}
          >
            {option().label}
          </button>
        )}
      </For>
    </div>
  );
}

export function Toggle(props: { name: string; on: boolean; disabled?: boolean; change: (on: boolean) => void }) {
  return (
    <button
      type="button" role="switch" class="uks-toggle" aria-checked={props.on ? 'true' : 'false'} aria-label={props.name} disabled={!!props.disabled}
      onClick={() => props.change(!props.on)}
    />
  );
}

/** A button of the drawing's: `white` is the one to press, `yellow` asks for attention. */
export function Button(props: { kind?: 'white' | 'yellow' | undefined; disabled?: boolean; tip?: string | undefined; label?: string; onClick: () => void; children: JSX.Element }) {
  const { tip } = usePage();
  return (
    <button
      type="button" class={['uks-button', props.kind]} disabled={!!props.disabled} title={tip(props.tip)} aria-label={props.label}
      onClick={() => props.onClick()}
    >
      {props.children}
    </button>
  );
}

/** A microphone's colour and mark, as on the TV. */
export function Badge(props: { color: MicColor; mark: MicMark; class?: string }) {
  return <span class={['uks-badge', `mark-${props.mark}`, props.class]} style={{ '--c': `var(--uks-${props.color})` }} aria-hidden="true" />;
}

export function ColorPicker(props: { name: string; value: MicColor; mark: MicMark; change: (color: MicColor) => void }) {
  const { t } = usePage();
  return (
    <div class="uks-swatches" role="radiogroup" aria-label={props.name}>
      <For each={MIC_COLORS}>
        {color => (
          <button
            type="button" role="radio" aria-checked={color === props.value ? 'true' : 'false'} aria-label={t(COLOR_NAMES[color])} title={t(COLOR_NAMES[color])}
            onClick={() => color !== props.value && props.change(color)}
          >
            <Badge color={color} mark="plain" />
          </button>
        )}
      </For>
    </div>
  );
}

export function MarkPicker(props: { name: string; value: MicMark; color: MicColor; change: (mark: MicMark) => void }) {
  const { t } = usePage();
  return (
    <div class="uks-swatches" role="radiogroup" aria-label={props.name}>
      <For each={MIC_MARKS}>
        {mark => (
          <button
            type="button" role="radio" aria-checked={mark === props.value ? 'true' : 'false'} aria-label={t(MARK_NAMES[mark])} title={t(MARK_NAMES[mark])}
            onClick={() => mark !== props.value && props.change(mark)}
          >
            <Badge color={props.color} mark={mark} />
          </button>
        )}
      </For>
    </div>
  );
}
