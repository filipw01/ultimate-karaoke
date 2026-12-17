import { Show, createSignal, onSettled, untrack } from 'solid-js';
import { Drag, placeOf, valueAfterKey } from '../fader.ts';
import type { FaderRange } from '../fader.ts';
import { MeterState, SEGMENTS, fractionOfDb } from '../meter.ts';
import type { MeterScale } from '../meter.ts';
import { frames, usePage } from './context.ts';

/** Lights the meter under a fader: 0 to 1, from the core's messages. Drawn with the next frame, past the reactive state. */
export type Hear = (amplitude: number) => void;

export interface FaderProps {
  /** For screen readers; `tip` for the mouse. */
  readonly name: string;
  readonly tip?: string;
  readonly range: FaderRange;
  readonly value: number;
  readonly text: string;
  readonly onInput: (value: number) => void;
  readonly disabled?: boolean;
  /** With a level meter as its track. `hear` is given once. */
  readonly meter?: { readonly scale: MeterScale; readonly hear: (hear: Hear) => void };
  /** Needs a meter: what is below it is shaded, and a handle under the track moves it. */
  readonly gate?: { readonly name: string; readonly range: FaderRange; readonly value: number; readonly text: string; readonly onInput: (db: number) => void };
}

/** A fader for levels: only the knob moves it, a double click on the knob puts it back, the arrow keys step. */
export function Fader(props: FaderProps) {
  const { tip } = usePage();
  let track!: HTMLDivElement;
  const gatePlace = () => (props.meter && props.gate ? fractionOfDb(props.meter.scale, props.gate.value) : 0);

  return (
    <div class={['ukd-fader', { 'with-gate': !!props.gate }]} title={tip(props.tip)}>
      <div class="track" ref={el => (track = el)}>
        <Show when={props.meter} fallback={<div class="line"><div style={{ width: `${placeOf(props.range, props.value) * 100}%` }} /></div>}>
          {meter => <Meter scale={meter().scale} hear={meter().hear} />}
        </Show>
        <Show when={props.gate}>
          {gate => (
            <>
              <div class="below-gate" style={{ width: `${gatePlace() * 100}%` }} />
              <Knob
                class="gate" name={gate().name} text={gate().text} range={gate().range} value={gate().value} onInput={db => gate().onInput(db)}
                scale={{ ...gate().range, min: props.meter!.scale.minDb, max: props.meter!.scale.maxDb }} track={() => track}
              />
            </>
          )}
        </Show>
        <Knob
          class="knob" name={props.name} text={props.text} range={props.range} scale={props.range} value={props.value} disabled={props.disabled}
          onInput={value => props.onInput(value)} track={() => track}
        />
      </div>
    </div>
  );
}

/** `scale`: what the whole track stands for; `range`: how far the knob goes on it. */
function Knob(props: {
  class: string; name: string; text: string; range: FaderRange; scale: FaderRange; value: number; disabled?: boolean | undefined; onInput: (value: number) => void; track: () => HTMLElement;
}) {
  const [drag, setDrag] = createSignal<Drag | null>(null);
  const at = (event: PointerEvent): number => {
    const { left, width } = props.track().getBoundingClientRect();
    return width > 0 ? (event.clientX - left) / width : 0;
  };
  const input = (value: number) => {
    const { min, max } = props.range;
    const inRange = Math.min(max, Math.max(min, value));
    if (inRange !== props.value) props.onInput(inRange);
  };
  return (
    <div
      class={[props.class, { dragged: drag() !== null }]}
      style={{ left: `${placeOf(props.scale, props.value) * 100}%` }}
      role="slider"
      tabindex={props.disabled ? -1 : 0}
      aria-label={props.name}
      aria-valuemin={props.range.min}
      aria-valuemax={props.range.max}
      aria-valuenow={props.value}
      aria-valuetext={props.text}
      aria-disabled={props.disabled ? 'true' : undefined}
      onPointerDown={event => {
        if (event.button !== 0 || props.disabled) return;
        event.currentTarget.setPointerCapture(event.pointerId);
        setDrag(new Drag(props.scale, props.value, at(event)));
      }}
      onPointerMove={event => {
        const value = drag()?.to(at(event));
        if (value !== undefined) input(value);
      }}
      onLostPointerCapture={() => setDrag(null)}
      onDblClick={() => !props.disabled && input(props.range.reset)}
      onKeyDown={event => {
        const value = props.disabled || event.ctrlKey || event.altKey || event.metaKey ? null : valueAfterKey(props.range, props.value, event.key);
        if (value === null) return;
        event.preventDefault();
        event.stopPropagation();
        input(value);
      }}
    />
  );
}

function Meter(props: { scale: MeterScale; hear: (hear: Hear) => void }) {
  let lit!: HTMLDivElement;
  let peak!: HTMLDivElement;
  const state = new MeterState(untrack(() => props.scale));
  let drawnLit = -1;
  let drawnPeak = -1;
  /** Only what changed: a meter that says the same costs nothing. */
  const draw = (nowMs: number): boolean => {
    const goesOn = state.pass(nowMs);
    if (state.lit !== drawnLit) {
      drawnLit = state.lit;
      // Cut in the gap after the last one
      lit.style.clipPath = `inset(0 calc(100% - (100% + 2px) * ${drawnLit / SEGMENTS} + 1px) 0 0)`;
    }
    if (state.peak !== drawnPeak) {
      drawnPeak = state.peak;
      peak.style.transform = `translateX(${(drawnPeak * 100).toFixed(2)}%)`;
      peak.style.visibility = drawnPeak > 0.001 ? 'visible' : 'hidden';
    }
    return goesOn;
  };
  onSettled(() => {
    frames.start(draw);
    props.hear(amplitude => {
      state.hear(amplitude, performance.now());
      frames.start(draw);
    });
    return () => frames.stop(draw);
  });
  return (
    <div class="meter" aria-hidden="true">
      <div class="segments-of dim" />
      <div class="segments-of" ref={el => (lit = el)} />
      <div class="peak" ref={el => (peak = el)} />
    </div>
  );
}
