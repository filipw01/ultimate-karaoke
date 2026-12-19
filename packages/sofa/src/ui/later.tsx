/**
 * Controls of the drawing that the overseer took off the pages for now (2026-12-19): nothing is built underneath them. Kept so they
 * can come back; nothing mounts them today.
 */
import { LAST_NAMES, MIC_GONE_NAMES, OUTPUT_BACK_NAMES, OUTPUT_GONE_NAMES } from '../names.ts';
import { VOLUME, volumeDb } from '../slider.ts';
import { usePage } from './context.tsx';
import { Box, Segmented, Toggle } from './parts.tsx';
import { Slider } from './slider.tsx';

/** What the song does when a microphone goes away (today: it goes on). */
export type MicGone = 'GoOn' | 'Pause';
/** What happens when the output goes away, and when it is back (today: another stands in; the room chooses it again). */
export type OutputGone = 'StandIn' | 'Pause';
export type OutputBack = 'BetweenSongs' | 'Ask';
/** How long a volume changed on a phone lasts (today: the phone's "Keep for the next songs"). */
export type PhoneVolumesLast = 'Song' | 'Changed';

export function MicGoneRow(props: { value: MicGone; change: (value: MicGone) => void }) {
  const { t } = usePage();
  return (
    <>
      <span>{t('mics.gone')}</span>
      <Segmented name={t('mics.gone')} value={props.value} options={(['GoOn', 'Pause'] as const).map(value => ({ value, label: t(MIC_GONE_NAMES[value]) }))} change={props.change} />
    </>
  );
}

export function OutputGoneRows(props: { gone: OutputGone; back: OutputBack; changeGone: (value: OutputGone) => void; changeBack: (value: OutputBack) => void }) {
  const { t } = usePage();
  return (
    <>
      <span>{t('sound.gone')}</span>
      <Segmented name={t('sound.gone')} value={props.gone} options={(['StandIn', 'Pause'] as const).map(value => ({ value, label: t(OUTPUT_GONE_NAMES[value]) }))} change={props.changeGone} />
      <span>{t('sound.back')}</span>
      <Segmented name={t('sound.back')} value={props.back} options={(['BetweenSongs', 'Ask'] as const).map(value => ({ value, label: t(OUTPUT_BACK_NAMES[value]) }))} change={props.changeBack} />
    </>
  );
}

export function PhoneVolumesBox(props: { anyone: boolean; last: PhoneVolumesLast; changeAnyone: (on: boolean) => void; changeLast: (last: PhoneVolumesLast) => void }) {
  const { t } = usePage();
  return (
    <Box title={t('sound.phones')}>
      <div class="uks-fields wide">
        <span>{t('sound.phones.anyone')}</span>
        <span><Toggle name={t('sound.phones.anyone')} on={props.anyone} change={props.changeAnyone} /></span>
        <span>{t('sound.phones.last')}</span>
        <Segmented
          name={t('sound.phones.last')} value={props.last} disabled={!props.anyone}
          options={(['Song', 'Changed'] as const).map(value => ({ value, label: t(LAST_NAMES[value]) }))} change={props.changeLast}
        />
      </div>
    </Box>
  );
}

/** "Songs without separate tracks: 16 of 666" (decided against: a one-track song has no Music knob). */
export function OneTrackRow(props: { value: number; count: number; of: number; change: (gain: number) => void }) {
  const { t } = usePage();
  return (
    <div class="uks-volume">
      <b>{t('volume.one_track')}<small>{t('volume.one_track_note', props.count, props.of)}</small></b>
      <Slider name={t('volume.one_track')} scale={VOLUME} value={props.value} onInput={props.change} />
      <span class="uks-db">{volumeDb(props.value)}</span>
    </div>
  );
}
