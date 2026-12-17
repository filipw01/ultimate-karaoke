import { For, Show, createEffect, createSignal, onSettled } from 'solid-js';
import { DIFFICULTIES, DJ } from '../audio-host.ts';
import type { AudioInputHost, AudioView, Difficulty, DjMicView, Meter, MicOption, PlayerView } from '../audio-host.ts';
import { MICROPHONE } from '../meter.ts';
import { GATE, INPUT_GAIN, MicTests, NO_NOTE, djMicTip, gainText, gateText, micKey, micOf, mixLevel, msText, noteText } from '../microphone.ts';
import { quietText } from '../mix.ts';
import type { Page, TextKey } from '../texts.ts';
import { PageContext, createSetting, usePage, useRun } from './context.ts';
import { Dropdown, IconButton, StartStop } from './controls.tsx';
import type { Choice } from './controls.tsx';
import { Fader } from './fader.tsx';
import type { Hear } from './fader.tsx';
import { Icon } from './icon.tsx';
import { MixFader } from './mix-fader.tsx';

export interface AudioInputProps {
  readonly page: Page;
  readonly view: AudioView;
  readonly host: AudioInputHost;
}

/** The players' microphones and the DJ's. When it closes, no microphone stays open that was opened here. */
export function AudioInput(props: AudioInputProps) {
  return (
    <PageContext value={props.page}>
      <Panel {...props} />
    </PageContext>
  );
}

/** null: the microphone is closed. */
type ShowMeter = (meter: Meter | null) => void;

function Panel(props: AudioInputProps) {
  const { t } = usePage();
  const run = useRun();
  const players = () => props.view.input.players;
  const calibration = () => props.view.input.calibration;
  const isCalibrating = () => !!calibration()?.running;
  const [version, setVersion] = createSignal(0);
  const tests = new MicTests(ids => props.host.testMics(ids), () => setVersion(n => n + 1));
  const open = () => players().filter(player => player.open).map(player => player.id);

  const cards = new Map<number, ShowMeter>();
  onSettled(() => {
    const stop = props.host.onMeters(meters => {
      for (const meter of meters) cards.get(meter.playerId)?.(meter);
    });
    return () => {
      stop();
      if (isCalibrating()) run(() => props.host.stopCalibration());
      run(() => props.host.stopTests());
    };
  });

  return (
    <div class="ukd-panel">
      <div class="ukd-actions">
        <IconButton icon="refresh" name={t('audio_input.refresh_device_list_stop')} onClick={() => run(() => props.host.refreshDevices())} />
      </div>
      <For each={players()} keyed={player => player.id}>
        {player => (
          <PlayerCard
            player={player()} host={props.host} inSong={props.view.input.inSong} gameName={props.view.output.gameName}
            calibration={calibration()?.playerId === player().id ? calibration()! : null} isCalibrating={isCalibrating()}
            isTested={(version(), tests.isOn(player().id, open()))} toggleTest={() => run(() => tests.toggle(player().id, open()))}
            shows={show => void cards.set(player().id, show)}
          />
        )}
      </For>
      <DjCard mic={props.view.djMic} host={props.host} shows={show => void cards.set(DJ, show)} />
      <Show when={props.view.input.status}><p class="ukd-missing small" role="status">{props.view.input.status}</p></Show>
    </div>
  );
}

function PlayerCard(props: {
  player: PlayerView; host: AudioInputHost; inSong: boolean; gameName: string; calibration: AudioView['input']['calibration']; isCalibrating: boolean;
  isTested: boolean; toggleTest: () => void; shows: (show: ShowMeter) => void;
}) {
  const { t, tip } = usePage();
  const run = useRun();
  const id = () => props.player.id;
  let note!: HTMLSpanElement;
  let heard: ShowMeter = () => {};
  const [quiet, setQuiet] = createSignal<TextKey | null>(null);

  /** Past the reactive state: 20 times a second. */
  const show: ShowMeter = meter => {
    const text = !meter ? '' : meter.gated ? t('audio_input.gated') : noteText(meter);
    if (note.textContent !== text) note.textContent = text;
    heard(meter);
    setQuiet(quietText(meter?.quiet));
  };
  onSettled(() => props.shows(show));
  createEffect(() => props.player.open, isOpen => {
    if (isOpen) note.textContent ||= NO_NOTE;
    else show(null);
  });

  const choices = (): Choice[] => [
    { value: '', label: t('audio_input.no_mic') },
    ...props.player.micOptions.map(option => ({
      value: micKey(option.mic), label: option.usedBy ? t('audio_input.used_by', option.label, option.usedBy) : option.label, note: option.note,
      disabled: option.usedBy !== null,
    })),
  ];
  return (
    <section class="card ukd-mic" aria-label={props.player.name}>
      <div class="ukd-head">
        <span class="ukd-dot" style={{ background: `var(--player-${props.player.color})` }} />
        <h3 class="title ukd-grow">{props.player.name}</h3>
        <span class="muted ukd-note" title={tip(t('audio_input.detected_note_gated_below'))} ref={el => (note = el)} />
      </div>
      <div class="ukd-row">
        <Dropdown
          name={props.player.name} options={choices()} value={micKey(props.player.mic)}
          change={key => run(() => props.host.setMic(id(), micOf(key, props.player.micOptions)))}
        />
        <StartStop
          on={props.isTested} icon="mic" stopIcon="stop" start={t('audio_input.test')} stop={t('audio_input.stop')}
          tip={t(props.inSong ? 'sync.not_while_song' : 'audio_input.open_mic_live_meter')} disabled={!props.player.mic || props.inSong || props.isCalibrating}
          onClick={() => props.toggleTest()}
        />
      </div>
      <Show when={props.player.micNote}>{text => <p class={['small', props.player.micBlocked ? 'ukd-missing' : 'muted']} role="status">{text()}</p>}</Show>
      <MicFaders
        name={props.player.name} inputGainDb={props.player.inputGainDb} gateDb={props.player.gateDb} mix={props.player.mixGain} mixTip={t('audio_input.mix_knob')}
        setInputGain={db => props.host.setInputGain(id(), db)} setGate={db => props.host.setGate(id(), db)} setMix={gain => props.host.setMixGain(id(), gain)}
        hears={hear => (heard = hear)}
      />
      <Show when={quiet()}>{text => <p class="ukd-missing small" role="status">{t(text())}</p>}</Show>
      <DifficultyOf value={props.player.difficulty} isLocked={props.inSong} change={next => run(() => props.host.setDifficulty(id(), next))} />
      <div class="ukd-calibration">
        <div class="ukd-row">
          <span class="muted small ukd-grow" title={tip(t('audio_input.how_much_later_mic'))}>
            {t(props.player.calibrated ? 'audio_input.mic_delay' : 'audio_input.mic_delay_estimated', msText(props.player.micDelayMs))}
          </span>
          <Show
            when={props.calibration?.running}
            fallback={
              <span title={tip(t(props.inSong ? 'sync.not_while_song' : 'audio_input.measures_mic_s_delay'))}>
                <button type="button" class="button ukd-small" disabled={props.isCalibrating || props.inSong} onClick={() => run(() => props.host.calibrate(id()))}>
                  <Icon name="timer" class="sm" />
                  {t('audio_input.calibrate')}
                </button>
              </span>
            }
          >
            <button type="button" class="button stop ukd-small" onClick={() => run(() => props.host.stopCalibration())}>
              <Icon name="stop" class="sm" />
              {t('audio_input.stop')}
            </button>
          </Show>
        </div>
        <Show when={props.player.mic}>
          <p class={['small', props.player.calibrated ? 'ukd-ok' : 'ukd-missing']}>
            {t(props.player.calibrated ? 'audio_input.calibrated_for' : 'audio_input.not_calibrated_for', props.gameName)}
          </p>
        </Show>
        <Show when={props.calibration}>
          {calibration => (
            <>
              <p class="small" role="status">{calibration().text}</p>
              <Show when={calibration().running && calibration().trialsMs.length > 0}>
                <p class="ukd-trials small"><For each={calibration().trialsMs} keyed={false}>{ms => <span>{msText(ms())}</span>}</For></p>
              </Show>
            </>
          )}
        </Show>
      </div>
    </section>
  );
}

/** Gain and gate in one, and what the speakers get. Both meters are on the microphones' scale. */
function MicFaders(props: {
  name: string; inputGainDb: number; gateDb: number; mix: number; mixTip: string; setInputGain: (db: number) => Promise<void>; setGate: (db: number) => Promise<void>;
  setMix: (gain: number) => Promise<void>; hears: (hear: ShowMeter) => void;
}) {
  const { t, tip } = usePage();
  const gain = createSetting(() => props.inputGainDb, db => props.setInputGain(db));
  const gate = createSetting(() => props.gateDb, db => props.setGate(db));
  const mix = createSetting(() => props.mix, value => props.setMix(value));
  let hearGain: Hear = () => {};
  let hearMix: Hear = () => {};
  // The level that comes after a change already has the new gain in it; the mix is ours to apply.
  let mixNow = 0;
  createEffect(mix.value, value => void (mixNow = value));
  onSettled(() => props.hears(meter => {
    hearGain(meter?.level ?? 0);
    hearMix(meter ? mixLevel(meter, mixNow) : 0);
  }));
  return (
    <div class="ukd-faders">
      <span class="label" title={tip(t('audio_input.gain_gate_tip'))}>GAIN</span>
      <Fader
        name={`${props.name}: GAIN`} tip={t('audio_input.gain_gate_tip')} range={INPUT_GAIN} value={gain.value()} text={gainText(gain.value())} onInput={gain.set}
        meter={{ scale: MICROPHONE, hear: hear => (hearGain = hear) }}
        gate={{ name: `${props.name}: GATE`, range: GATE, value: gate.value(), text: gateText(gate.value()), onInput: gate.set }}
      />
      <span class="muted ukd-value">{gainText(gain.value())}<small>{gateText(gate.value())}</small></span>
      <span class="label" title={tip(props.mixTip)}>MIX</span>
      <MixFader name={`${props.name}: MIX`} tip={props.mixTip} mix={mix.value()} set={mix.set} hear={hear => (hearMix = hear)} />
    </div>
  );
}

const HINTS = { Easy: 'difficulty.easy_hint', Medium: 'difficulty.medium_hint', Hard: 'difficulty.hard_hint' } as const;
const NAMES = { Easy: 'difficulty.Easy', Medium: 'difficulty.Medium', Hard: 'difficulty.Hard' } as const;

/** Fixed from the countdown until the song ends, as on the singer's phone. */
function DifficultyOf(props: { value: Difficulty; isLocked: boolean; change: (difficulty: Difficulty) => void }) {
  const { t } = usePage();
  return (
    <div class="ukd-difficulty">
      <span class="muted">{t('difficulty.title')}</span>
      <Dropdown
        name={t('difficulty.title')} options={DIFFICULTIES.map(value => ({ value, label: t(NAMES[value]) }))} value={props.value} disabled={props.isLocked}
        tip={t(props.isLocked ? 'difficulty.locked' : 'difficulty.tip')} change={value => props.change(value as Difficulty)}
      />
      <span class="muted small">{t(HINTS[props.value])}</span>
    </div>
  );
}

/** For announcements while no song runs. One switched on by Test here goes off with the panel. */
function DjCard(props: { mic: DjMicView; host: AudioInputHost; shows: (show: ShowMeter) => void }) {
  const { t } = usePage();
  const run = useRun();
  let heard: ShowMeter = () => {};
  onSettled(() => props.shows(meter => heard(meter)));
  createEffect(() => props.mic.on, on => {
    if (!on) heard(null);
  });
  const choices = (): Choice[] => [
    { value: '', label: t('audio_input.no_mic') }, ...props.mic.micOptions.map((option: MicOption) => ({ value: micKey(option.mic), label: option.label, note: option.note })),
  ];
  const chosenNote = () => props.mic.micOptions.find(option => micKey(option.mic) === micKey(props.mic.mic))?.note;
  return (
    <section class="card ukd-mic" aria-label={t('dj_mic.title')}>
      <div class="ukd-head">
        <Icon name="djMic" class="md" />
        <h3 class="title ukd-grow">{t('dj_mic.title')}</h3>
      </div>
      <div class="ukd-row">
        <Dropdown name={t('dj_mic.title')} options={choices()} value={micKey(props.mic.mic)} change={key => run(() => props.host.setDjMic(micOf(key, props.mic.micOptions)))} />
        <StartStop
          on={props.mic.on || props.mic.connecting} icon="mic" stopIcon="stop" start={t('audio_input.test')} stop={t('audio_input.stop')} tip={t(djMicTip(props.mic))}
          disabled={!props.mic.on && !props.mic.connecting && !props.mic.canTurnOn} onClick={() => run(() => props.host.toggleDjMic(true))}
        />
      </div>
      <Show when={chosenNote()}>{text => <p class="muted small" role="status">{text()}</p>}</Show>
      <MicFaders
        name={t('dj_mic.title')} inputGainDb={props.mic.inputGainDb} gateDb={props.mic.gateDb} mix={props.mic.volume} mixTip={t('dj_mic.volume_tip')}
        setInputGain={db => props.host.setDjMicGain(db)} setGate={db => props.host.setDjMicGate(db)} setMix={volume => props.host.setDjMicVolume(volume)}
        hears={hear => (heard = hear)}
      />
      <p class="muted small">{t('dj_mic.hint')}</p>
    </section>
  );
}
