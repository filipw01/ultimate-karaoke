/** The page Microphones, as drawn (docs/ui/tv-settings.html): the table, the chosen microphone's card, and what is the same for all. */
import { For, Show, createEffect, createMemo, createSignal, onSettled, untrack } from 'solid-js';
import { MICROPHONE, fractionOf, fractionOfDb } from '../meter.ts';
import { NO_NOTE, noteText } from '../microphone.ts';
import { createSetting } from './context.tsx';
import { useRun } from './context.tsx';
import { Dropdown } from './controls.tsx';
import { DIFFICULTIES } from '../audio-host.ts';
import type { Meter, Mic } from '../audio-host.ts';
import { DIFFICULTY_NAMES, SIDE_NAMES, START_NAMES } from '../names.ts';
import type { MicView, MicrophonesHost, MicrophonesView } from '../settings-host.ts';
import { GATE, INPUT_GAIN, MIC_DELAY, MIX, VOLUME } from '../slider.ts';
import { usePage } from './context.tsx';
import { PageHead } from './page-head.tsx';
import { Badge, Box, Button, ColorPicker, MarkPicker, Segmented, Toggle } from './parts.tsx';
import { Slider } from './slider.tsx';

export interface MicrophonesProps {
  readonly view: MicrophonesView;
  readonly host: MicrophonesHost;
}

/** null: the microphone is closed. */
type ShowMeter = (meter: Meter | null) => void;

const SIDES = ['Left', 'Right', 'Mono'] as const;

/** While the page is open every microphone that can be heard is tested, so its meter moves; none is heard in the speakers unless asked. */
export function Microphones(props: MicrophonesProps) {
  const { t } = usePage();
  const run = useRun();
  const mics = () => props.view.mics;
  const [chosenId, choose] = createSignal<number | null>(null);
  const chosen = createMemo(() => mics().find(mic => mic.id === chosenId()) ?? mics()[0] ?? null);
  const step = () => props.view.calibration?.step;
  const isCalibrating = () => !!props.view.calibration?.running;

  const rows = new Map<number, ShowMeter>();
  /** Which are tested, told again only when it changes; none while a song runs, when the core refuses tests. */
  const tested = createMemo(() => (props.view.inSong ? null : mics().filter(mic => mic.mic && mic.connected && !mic.offTonight).map(mic => mic.id).join()));
  createEffect(tested, ids => {
    if (ids !== null) run(() => untrack(() => props.host).testMics(ids ? ids.split(',').map(Number) : []));
  });
  onSettled(() => {
    const stop = props.host.onMeters(meters => {
      for (const meter of meters) rows.get(meter.playerId)?.(meter);
    });
    return () => {
      stop();
      if (isCalibrating()) run(() => props.host.stopCalibration());
      run(() => props.host.stopTests());
    };
  });

  function Guide() {
    let root!: HTMLDivElement;
    onSettled(() => props.host.check!.mount(root));
    return <div class="mg-host" ref={el => (root = el)} />;
  }
  const setUp = () => mics().filter(mic => mic.mic).length;
  const connected = () => mics().filter(mic => mic.mic && mic.connected).length;
  return (
    <>
      <Show when={props.host.check?.player !== undefined}><Guide /></Show>
      <PageHead title={t('settings.page.microphones')} description={t('mics.summary', setUp(), connected())}>
        <Show when={props.host.check}>
          <Button kind="white" disabled={props.view.inSong || isCalibrating() || !tested()} onClick={() => props.host.check!.start(chosen()?.id ?? 0)}>
            {props.host.check!.label}
          </Button>
        </Show>
        <Button onClick={() => run(() => props.host.refreshDevices())}>{t('mics.refresh')}</Button>
        <Button disabled={props.view.inSong || isCalibrating() || connected() === 0} onClick={() => run(() => props.host.calibrateAll())}>
          {isCalibrating() && step() ? t('mics.calibrating_of', step()!.at, step()!.of) : t('mics.calibrate_all')}
        </Button>
      </PageHead>
      <div class="uks-mics" role="table" aria-label={t('settings.page.microphones')}>
        <div class="uks-row head" role="row">
          <span role="columnheader">{t('mics.column.mic')}</span>
          <span role="columnheader">{t('mics.column.hears')}</span>
          <span role="columnheader">{t('mics.column.gain')}</span>
          <span role="columnheader">{t('mics.column.gate')}</span>
          <span role="columnheader">{t('mics.column.mix')}</span>
          <span role="columnheader">{t('mics.column.delay')}</span>
        </div>
        <For each={mics()} keyed={mic => mic.id}>
          {mic => (
            <MicRow
              mic={mic()} host={props.host} view={props.view} chosen={chosen()?.id === mic().id} choose={() => choose(mic().id)}
              shows={show => void rows.set(mic().id, show)}
            />
          )}
        </For>
      </div>
      <Show when={props.view.inSong}><p class="uks-note warn" role="status">{t('mics.in_song')}</p></Show>
      <Show when={props.view.status}><p class="uks-note warn" role="status">{props.view.status}</p></Show>
      <div class="uks-two">
        {/* One card, made again only for another microphone: a new view must not take the name being typed */}
        <For each={chosen() ? [chosen()!] : []} keyed={mic => mic.id}>{mic => <MicCard mic={mic()} host={props.host} view={props.view} />}</For>
        <AllMics view={props.view} host={props.host} chosen={chosen()} choose={id => void choose(id)} />
      </div>
    </>
  );
}

function MicRow(props: { mic: MicView; host: MicrophonesHost; view: MicrophonesView; chosen: boolean; choose: () => void; shows: (show: ShowMeter) => void }) {
  const { t } = usePage();
  const run = useRun();
  const id = () => props.mic.id;
  const gain = createSetting(() => props.mic.inputGainDb, db => props.host.setInputGain(id(), db));
  const gate = createSetting(() => props.mic.gateDb, db => props.host.setGate(id(), db));
  const mix = createSetting(() => props.mic.mixGain, value => props.host.setMixGain(id(), value));
  const delay = createSetting(() => props.mic.micDelayMs, ms => props.host.setMicDelay(id(), ms));
  const calibration = () => (props.view.calibration?.playerId === id() ? props.view.calibration : null);
  const calibrating = () => !!calibration()?.running;
  const canHear = () => !!props.mic.mic && props.mic.connected && !props.mic.offTonight;

  let fill!: HTMLElement;
  let note!: HTMLElement;
  /** Past the reactive state: 20 times a second. */
  const show: ShowMeter = meter => {
    const width = meter ? `${(fractionOf(MICROPHONE, meter.level) * 100).toFixed(1)}%` : '0%';
    if (fill.style.width !== width) fill.style.width = width;
    fill.classList.toggle('gated', !!meter?.gated);
    const text = !meter ? NO_NOTE : meter.gated ? t('mics.gated') : noteText({ midiNote: meter.midiNote, frequencyHz: null });
    if (note.textContent !== text) note.textContent = text;
    note.classList.toggle('quiet', !meter || meter.gated || meter.midiNote === null);
  };
  onSettled(() => props.shows(show));
  createEffect(canHear, can => void (can || show(null)));

  const device = () => {
    if (!props.mic.mic) return t('mics.no_device');
    const label = props.mic.phone ? t('mics.phone') : props.mic.deviceLabel;
    return props.mic.connected ? label : t('mics.not_connected', label);
  };
  return (
    <div class={['uks-row', { sel: props.chosen, off: props.mic.offTonight }]} role="row" onPointerDown={() => props.choose()}>
      <span role="cell" class="uks-name">
        <Badge color={props.mic.color} mark={props.mic.mark} />
        <button type="button" aria-pressed={props.chosen ? 'true' : 'false'} onClick={() => props.choose()}>
          <b>{props.mic.micName}</b>
          <small class={{ warn: !!props.mic.mic && !props.mic.connected }}>{props.mic.offTonight ? t('mics.state.off') : device()}</small>
        </button>
      </span>
      <span role="cell" class="uks-hears">
        <span class="uks-level" aria-hidden="true">
          <i ref={el => (fill = el)} />
          <u style={{ left: `${fractionOfDb(MICROPHONE, gate.value()) * 100}%` }} />
        </span>
        <span class="uks-pitch quiet" title={t('mics.hears_tip')} ref={el => (note = el)}>{NO_NOTE}</span>
      </span>
      <span role="cell">
        <Slider name={t('mics.gain_of', props.mic.micName)} scale={INPUT_GAIN} value={gain.value()} onInput={gain.set} valueAt="above" />
      </span>
      <span role="cell">
        <Slider name={t('mics.gate_of', props.mic.micName)} scale={GATE} value={gate.value()} onInput={gate.set} valueAt="above" />
      </span>
      <span role="cell">
        <Slider name={t('mics.mix_of', props.mic.micName)} scale={MIX} value={mix.value()} onInput={mix.set} valueAt="above" />
      </span>
      <span role="cell" class="uks-delay">
        <Slider
          name={t('mics.delay_of', props.mic.micName)} scale={MIC_DELAY} value={delay.value()} onInput={delay.set} valueAt="above"
          text={props.mic.calibrated ? undefined : `~${MIC_DELAY.text(delay.value())}`} warn={!props.mic.calibrated} disabled={calibrating()}
        />
        <Button
          kind={props.mic.calibrated || calibrating() ? undefined : 'yellow'} tip={t('mics.calibrate_tip')}
          disabled={!calibrating() && (props.view.inSong || !canHear() || !!props.view.calibration?.running)}
          onClick={() => run(() => (calibrating() ? props.host.stopCalibration() : props.host.calibrate(id())))}
        >
          {t(calibrating() ? 'mics.stop' : 'mics.calibrate')}
        </Button>
      </span>
    </div>
  );
}

function MicCard(props: { mic: MicView; host: MicrophonesHost; view: MicrophonesView }) {
  const { t } = usePage();
  const run = useRun();
  const id = () => props.mic.id;
  const [sure, setSure] = createSignal(false);
  const device = () => props.view.devices.find(one => one.deviceId === props.mic.mic?.deviceId) ?? null;
  const usedBy = (mic: Mic) => props.mic.micOptions.find(option => option.mic.deviceId === mic.deviceId && option.mic.side === mic.side)?.usedBy ?? null;
  const choices = () => [
    { value: '', label: t('mics.no_device') },
    ...props.view.devices.map(one => ({ value: one.deviceId, label: one.label })),
  ];
  const chooseDevice = (deviceId: string) => {
    const stereo = props.view.devices.find(one => one.deviceId === deviceId)?.stereo ?? false;
    const side = stereo && props.mic.mic ? props.mic.mic.side : 'Mono';
    run(() => props.host.setMic(id(), deviceId ? { deviceId, side } : null));
  };
  const state = () => {
    const now = t(props.mic.offTonight ? 'mics.state.off' : !props.mic.mic ? 'mics.state.none' : props.mic.connected ? 'mics.state.connected' : 'mics.state.missing');
    return props.mic.micNote ? `${now} · ${props.mic.micNote}` : now;
  };
  const calibration = () => (props.view.calibration?.playerId === id() ? props.view.calibration : null);
  const heard = () => props.view.heardId === id();

  return (
    <Box title={props.mic.micName}>
      <div class="uks-fields">
        <span>{t('mics.name')}</span>
        <span>
          <input
            class="uks-input" type="text" maxlength="24" aria-label={t('mics.name')} value={props.mic.micName}
            onChange={event => {
              const name = event.currentTarget.value.trim();
              if (name && name !== props.mic.micName) run(() => props.host.setMicName(id(), name));
              else event.currentTarget.value = props.mic.micName;
            }}
            onKeyDown={event => {
              if (event.key === 'Enter') event.currentTarget.blur();
              else if (event.key === 'Escape') {
                event.stopPropagation();
                event.currentTarget.value = props.mic.micName;
                event.currentTarget.blur();
              }
            }}
          />
        </span>
        <span>{t('mics.color')}</span>
        <ColorPicker name={t('mics.color')} value={props.mic.color} mark={props.mic.mark} change={color => run(() => props.host.setColor(id(), color))} />
        <span>{t('mics.mark')}</span>
        <MarkPicker name={t('mics.mark')} value={props.mic.mark} color={props.mic.color} change={mark => run(() => props.host.setMark(id(), mark))} />
        <span>{t('mics.device')}</span>
        <Show when={!props.mic.phone} fallback={<span>{t('mics.phone')}</span>}><span class="uks-line">
          <Dropdown name={t('mics.device')} options={choices()} value={props.mic.mic?.deviceId ?? ''} change={chooseDevice} />
          <Show when={props.mic.mic}>
            {mic => (
              <Segmented
                name={t('mics.side')} value={mic().side}
                options={SIDES.map(side => ({
                  value: side, label: t(SIDE_NAMES[side]),
                  disabled: (side !== 'Mono' && !device()?.stereo) || (usedBy({ deviceId: mic().deviceId, side }) !== null),
                }))}
                change={side => run(() => props.host.setMic(id(), { deviceId: mic().deviceId, side }))}
              />
            )}
          </Show>
        </span></Show>
        <span>{t('mics.state')}</span>
        <span class={{ warn: props.mic.micBlocked }}>{state()}</span>
        <span>{t('mics.column.delay')}</span>
        <span class={{ warn: !calibration() && !props.mic.calibrated }} role="status">
          {calibration()?.text ?? (props.mic.calibrated
            ? t('mics.delay_calibrated', props.view.outputName, MIC_DELAY.text(props.mic.micDelayMs))
            : t('mics.delay_estimated', props.view.outputName))}
        </span>
        <span>{t('mics.try')}</span>
        <span class="uks-line wrap">
          <Button
            disabled={props.view.inSong || !props.mic.mic || !props.mic.connected || props.mic.offTonight}
            onClick={() => run(() => props.host.setHeard(heard() ? null : id()))}
          >
            {t(heard() ? 'mics.test_stop' : 'mics.test')}
          </Button>
          <Button onClick={() => run(() => props.host.setOffTonight(id(), !props.mic.offTonight))}>
            {t(props.mic.offTonight ? 'mics.on_again' : 'mics.off_tonight')}
          </Button>
          <Button
            kind={sure() ? 'yellow' : undefined} disabled={props.view.inSong}
            onClick={() => {
              if (!sure()) setSure(true);
              else {
                setSure(false);
                run(() => props.host.forget(id()));
              }
            }}
          >
            {sure() ? t('mics.forget_sure', props.mic.micName) : t('mics.forget')}
          </Button>
        </span>
      </div>
    </Box>
  );
}

function AllMics(props: { view: MicrophonesView; host: MicrophonesHost; chosen: MicView | null; choose: (id: number) => void }) {
  const { t } = usePage();
  const run = useRun();
  const voices = createSetting(() => props.view.voicesVolume, gain => props.host.setVoicesVolume(gain));
  return (
    <Box title={t('mics.all')}>
      <div class="uks-fields wide">
        <span>{t('mics.difficulty')}</span>
        <Segmented
          name={t('mics.difficulty')} value={props.view.defaultDifficulty} disabled={props.view.inSong}
          options={DIFFICULTIES.map(value => ({ value, label: t(DIFFICULTY_NAMES[value]) }))} change={value => run(() => props.host.setDefaultDifficulty(value))}
        />
        <span>{t('mics.voices')}</span>
        <Slider name={t('mics.voices')} scale={VOLUME} value={voices.value()} onInput={voices.set} />
        <span>{t('mics.start_when')}</span>
        <Segmented
          name={t('mics.start_when')} value={props.view.startWhen}
          options={(['AllHeard', 'StartPressed'] as const).map(value => ({ value, label: t(START_NAMES[value]) }))} change={value => run(() => props.host.setStartWhen(value))}
        />
        <span>{t('mics.new_mic')}</span>
        <span class="uks-line">
          {t('mics.ask_name')}
          <Toggle name={t('mics.ask_name')} on={props.view.askNewMic} change={on => run(() => props.host.setAskNewMic(on))} />
        </span>
        <span>{t('mics.same_loudness')}</span>
        <span class="uks-line">
          {t('mics.copy_from', props.chosen?.micName ?? '')}
          <Button
            disabled={!props.chosen || props.view.mics.length < 2} tip={t('mics.copy_tip')}
            onClick={() => props.chosen && run(() => props.host.copyLoudness(props.chosen!.id))}
          >
            {t('mics.copy')}
          </Button>
        </span>
        <Show when={props.view.canAdd && !props.view.inSong}>
          <span />
          <span class="uks-line"><Button onClick={() => run(async () => props.choose(await props.host.addMic()))}>{t('mics.add')}</Button></span>
        </Show>
      </div>
    </Box>
  );
}
