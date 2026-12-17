import { MICROPHONE } from '../meter.ts';
import { MIX_KNOB, knobOfMix, mixOfKnob, mixText } from '../mix.ts';
import { Fader } from './fader.tsx';
import type { Hear } from './fader.tsx';

/** The MIX of a microphone and its value beside it. `mix` is a factor; above 1 it makes the voice louder. */
export function MixFader(props: { name: string; tip: string; mix: number; set: (mix: number) => void; disabled?: boolean; hear: (hear: Hear) => void }) {
  return (
    <>
      <Fader
        name={props.name} tip={props.tip} range={MIX_KNOB} value={knobOfMix(props.mix)} text={mixText(props.mix)} onInput={knob => props.set(mixOfKnob(knob))}
        disabled={!!props.disabled} meter={{ scale: MICROPHONE, hear: hear => props.hear(hear) }}
      />
      <span class="muted ukd-value">{mixText(props.mix)}</span>
    </>
  );
}
