/**
 * Controls of the drawing that the overseer took off the pages for now (2026-12-19): nothing is built underneath them. Kept so they
 * can come back; nothing mounts them today.
 */
import { VOLUME, volumeDb } from '../slider.ts';
import { Box, Segmented, Toggle } from './parts.tsx';
import { Slider } from './slider.tsx';

/** What the song does when a microphone goes away (today: it goes on). */
export type MicGone = 'GoOn' | 'Pause';
/** What happens when the output goes away, and when it is back (today: another stands in; the room chooses it again). */
export type OutputGone = 'StandIn' | 'Pause';
export type OutputBack = 'BetweenSongs' | 'Ask';
/** How long a volume changed on a phone lasts (today: the phone's "Keep for the next songs"). */
export type PhoneVolumesLast = 'Song' | 'Changed';

/** Keep deferred copy out of the shipped dictionaries. Supply localized labels if these controls return. */
type Choices<T extends string> = { name: string; options: Record<T, string> };

export function MicGoneRow(props: { labels: Choices<MicGone>; value: MicGone; change: (value: MicGone) => void }) {
  return (
    <>
      <span>{props.labels.name}</span>
      <Segmented name={props.labels.name} value={props.value} options={(['GoOn', 'Pause'] as const).map(value => ({ value, label: props.labels.options[value] }))} change={props.change} />
    </>
  );
}

export function OutputGoneRows(props: {
  goneLabels: Choices<OutputGone>;
  backLabels: Choices<OutputBack>;
  gone: OutputGone;
  back: OutputBack;
  changeGone: (value: OutputGone) => void;
  changeBack: (value: OutputBack) => void;
}) {
  return (
    <>
      <span>{props.goneLabels.name}</span>
      <Segmented name={props.goneLabels.name} value={props.gone} options={(['StandIn', 'Pause'] as const).map(value => ({ value, label: props.goneLabels.options[value] }))} change={props.changeGone} />
      <span>{props.backLabels.name}</span>
      <Segmented name={props.backLabels.name} value={props.back} options={(['BetweenSongs', 'Ask'] as const).map(value => ({ value, label: props.backLabels.options[value] }))} change={props.changeBack} />
    </>
  );
}

export function PhoneVolumesBox(props: {
  title: string;
  anyoneLabel: string;
  lastLabels: Choices<PhoneVolumesLast>;
  anyone: boolean;
  last: PhoneVolumesLast;
  changeAnyone: (on: boolean) => void;
  changeLast: (last: PhoneVolumesLast) => void;
}) {
  return (
    <Box title={props.title}>
      <div class="uks-fields wide">
        <span>{props.anyoneLabel}</span>
        <span><Toggle name={props.anyoneLabel} on={props.anyone} change={props.changeAnyone} /></span>
        <span>{props.lastLabels.name}</span>
        <Segmented
          name={props.lastLabels.name} value={props.last} disabled={!props.anyone}
          options={(['Song', 'Changed'] as const).map(value => ({ value, label: props.lastLabels.options[value] }))} change={props.changeLast}
        />
      </div>
    </Box>
  );
}

/** "Songs without separate tracks: 16 of 666" (decided against: a one-track song has no Music knob). */
export function OneTrackRow(props: { value: number; name: string; note: string; change: (gain: number) => void }) {
  return (
    <div class="uks-volume">
      <b>{props.name}<small>{props.note}</small></b>
      <Slider name={props.name} scale={VOLUME} value={props.value} onInput={props.change} />
      <span class="uks-db">{volumeDb(props.value)}</span>
    </div>
  );
}
