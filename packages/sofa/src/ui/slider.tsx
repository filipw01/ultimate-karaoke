/** The one slider of the settings (docs/ui rule 5). Only the knob moves with the pointer, as dj-panels' fader: a stray press on the track must not jump a level. */
import { For, Show, createSignal } from 'solid-js';
import { canStep, dragFrom, valueAfterKey } from '../slider.ts';
import type { Scale, ValuePlace } from '../slider.ts';
import { usePage } from './context.tsx';

export interface SliderProps {
  /** For screen readers, and in the names of − and +. */
  readonly name: string;
  readonly scale: Scale;
  readonly value: number;
  readonly onInput: (value: number) => void;
  /** Beside it (the default), or above it where room is tight. */
  readonly valueAt?: ValuePlace;
  /** Instead of the scale's text: "~45 ms". */
  readonly text?: string | undefined;
  /** The value in yellow: estimated, not measured. */
  readonly warn?: boolean;
  readonly disabled?: boolean;
  readonly tip?: string;
  /** Written under the track at their values: "cable ~15". The first starts there, the last ends there. */
  readonly marks?: readonly { readonly value: number; readonly label: string }[];
}

export function Slider(props: SliderProps) {
  const { t, tip } = usePage();
  const [drag, setDrag] = createSignal<((at: number) => number) | null>(null);
  let track!: HTMLDivElement;
  const text = () => props.text ?? props.scale.text(props.value);
  const input = (value: number) => {
    if (!props.disabled && value !== props.value) props.onInput(value);
  };
  const at = (event: PointerEvent): number => {
    const { left, width } = track.getBoundingClientRect();
    return width > 0 ? (event.clientX - left) / width : 0;
  };
  const step = (direction: -1 | 1) => (
    <button
      type="button" class="uks-step" tabindex="-1" aria-label={t(direction < 0 ? 'slider.less' : 'slider.more', props.name)}
      disabled={!!props.disabled || !canStep(props.scale, props.value, direction)} onMouseDown={event => event.preventDefault()}
      onClick={() => input(props.scale.next(props.value, direction))}
    >
      {direction < 0 ? '−' : '+'}
    </button>
  );

  return (
    <div class={['uks-slider', props.valueAt ?? 'beside', { disabled: !!props.disabled, 'with-marks': !!props.marks }]} title={tip(props.tip)}>
      <output class={['uks-value', { warn: !!props.warn }]} aria-hidden="true">{text()}</output>
      {step(-1)}
      <div class="uks-track" ref={el => (track = el)}>
        <Show when={props.marks}>
          {marks => (
            <div class="uks-marks" aria-hidden="true">
              <For each={marks()}>{mark => <span style={{ left: `${props.scale.place(mark.value) * 100}%` }}>{mark.label}</span>}</For>
            </div>
          )}
        </Show>
        <div class="uks-fill" style={{ width: `${props.scale.place(props.value) * 100}%` }} />
        <div
          class={['uks-knob', { dragged: drag() !== null }]}
          style={{ left: `${props.scale.place(props.value) * 100}%` }}
          role="slider"
          tabindex={props.disabled ? -1 : 0}
          aria-label={props.name}
          aria-valuemin={props.scale.min}
          aria-valuemax={props.scale.max}
          aria-valuenow={props.value}
          aria-valuetext={text()}
          aria-disabled={props.disabled ? 'true' : undefined}
          onPointerDown={event => {
            if (event.button !== 0 || props.disabled) return;
            event.currentTarget.setPointerCapture(event.pointerId);
            setDrag(() => dragFrom(props.scale, props.value, at(event)));
          }}
          onPointerMove={event => {
            const to = drag();
            if (to) input(to(at(event)));
          }}
          onLostPointerCapture={() => setDrag(null)}
          onDblClick={() => input(props.scale.reset)}
          onKeyDown={event => {
            const value = props.disabled || event.ctrlKey || event.altKey || event.metaKey ? null : valueAfterKey(props.scale, props.value, event.key);
            if (value === null) return;
            event.preventDefault();
            event.stopPropagation();
            input(value);
          }}
        />
      </div>
      {step(1)}
    </div>
  );
}
