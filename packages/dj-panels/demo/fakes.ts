/** A core that only pretends: it answers after a moment, changes its view as crates/uk-app does, and "hears" singers that are made up. */
import type {
  AudioInputHost, AudioOutputHost, AudioView, CalibrationView, DjMicView, Meter, Mic, MicOption, OutputOption, PlayerView,
} from '../src/audio-host.ts';
import { waitsForSongEnd } from '../src/displays.ts';
import type { DisplayId, DisplayView, DisplaysHost, DisplaysView, SingleScreenMode } from '../src/displays-host.ts';

const COLORS = ['blue', 'red', 'green', 'yellow'] as const;
const DEVICES = ['USB Mic', 'USB Mic (2)'];
const SPEAKERS: readonly OutputOption[] = [
  { key: 'alsa/speakers|0', label: 'Built-in Audio Analog Stereo (default)' },
  { key: 'alsa/hdmi|0', label: 'HDMI — BenQ MX525' },
  { key: 'alsa/scarlett|0', label: 'Scarlett 4i4 — Ch 1–2' },
  { key: 'alsa/scarlett|2', label: 'Scarlett 4i4 — Ch 3–4' },
];
const SIDES = { Left: 'Left', Right: 'Right', Mono: 'Mono (L+R)' } as const;
const same = (a: Mic | null, b: Mic | null): boolean => a?.deviceId === b?.deviceId && a?.side === b?.side;
const collide = (a: Mic | null, b: Mic): boolean => !!a && a.deviceId === b.deviceId && (a.side === b.side || a.side === 'Mono' || b.side === 'Mono');

export class FakeDesk implements AudioOutputHost, AudioInputHost {
  readonly calls: string[] = [];
  devices: readonly string[] = DEVICES;
  /** What another program does with a device. */
  notes: Readonly<Record<string, { readonly text: string; readonly blocked: boolean }>> = {};
  speakers: readonly OutputOption[] = SPEAKERS;
  /** The next command is refused with this. */
  refuses: string | null = null;
  /** The next microphones cannot be opened. */
  cannotOpen = false;
  /** The next calibration hears nothing. */
  hearsNothing = false;
  delayMs = 0;
  #view: AudioView;
  #listeners = new Set<(view: AudioView) => void>();
  #meters = new Set<(meters: readonly Meter[]) => void>();
  #tested: readonly number[] = [];
  #byTest = false;
  #stopped = false;
  readonly #wait: (ms: number) => Promise<void>;

  constructor(wait: (ms: number) => Promise<void> = ms => new Promise(done => setTimeout(done, ms))) {
    this.#wait = wait;
    const player = (id: number, mic: Mic | null): PlayerView => ({
      id, name: `Player ${id}`, color: COLORS[id - 1]!, active: true, mic, micNote: null, micBlocked: false, micOptions: [], inputGainDb: [-2, 4.5, 0, -6][id - 1]!, gateDb: -50, mixGain: 0.8, mixMuted: false,
      micDelayMs: id === 1 ? 212 : 160, calibrated: id === 1, open: false, difficulty: id === 3 ? 'Easy' : 'Medium',
    });
    this.#view = {
      revision: 1,
      input: {
        players: [
          player(1, { deviceId: 'USB Mic', side: 'Left' }), player(2, { deviceId: 'USB Mic', side: 'Right' }), player(3, { deviceId: 'USB Mic (2)', side: 'Mono' }), player(4, null),
        ],
        status: '', calibration: null, inSong: false,
      },
      output: {
        options: [], game: { key: SPEAKERS[0]!.key, name: 'Built-in Audio Analog Stereo', gain: 0.8 }, preview: { key: SPEAKERS[2]!.key, name: 'Scarlett 4i4', gain: 0.6 },
        gameName: 'Built-in Audio Analog Stereo', latencyMs: 15, syncTestRuns: false, syncTestBlocked: null,
      },
      djMic: { mic: null, micOptions: [], inputGainDb: -2, gateDb: -50, volume: 0.8, on: false, connecting: false, canTurnOn: false },
    };
    this.#tell({});
  }

  get view(): AudioView {
    return this.#view;
  }

  onView(listener: (view: AudioView) => void): () => void {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  }

  onMeters = (listener: (meters: readonly Meter[]) => void) => {
    this.#meters.add(listener);
    return () => void this.#meters.delete(listener);
  };

  get listening(): number {
    return this.#meters.size;
  }

  /** What the open microphones hear at this moment. */
  hear(ms: number): void {
    const meters = this.heard(ms, this.#view.input.players.filter(player => player.open).map(player => player.id));
    if (this.#view.djMic.on) meters.push({ playerId: 0, level: 0.15 + 0.1 * Math.sin(ms / 90), gated: false, midiNote: null, frequencyHz: null, quiet: 'None' });
    if (meters.length) for (const listener of this.#meters) listener(meters);
  }

  heard(ms: number, playerIds: readonly number[]): Meter[] {
    return playerIds.map(id => this.#player(id)).map((player): Meter => {
      // Somebody sings for three seconds, then breathes
      const at = ms / 1000 + player.id * 0.9;
      const sings = at % 4 < 3;
      const level = (sings ? 0.12 + 0.1 * Math.sin(at * 9) * Math.sin(at * 2.3) : 0.0012) * 10 ** ((player.inputGainDb + 2) / 20);
      const gated = 20 * Math.log10(level) < player.gateDb;
      const midiNote = sings && !gated ? 57 + player.id * 3 + Math.round(2 * Math.sin(at * 1.7)) : null;
      // The core watches the loudest of the last words; here it is the level of the words
      const loudest = 0.15 * 10 ** ((player.inputGainDb + 2) / 20);
      const isQuiet = !player.mixMuted && player.mixGain > 0 && 20 * Math.log10(loudest) > player.gateDb && 20 * Math.log10(loudest * player.mixGain) < -34;
      const quiet = !isQuiet ? 'None' : 10 ** (-31 / 20) / loudest <= 31.6 ? 'RaiseMix' : 'RaiseGain';
      return { playerId: player.id, level, gated, midiNote, frequencyHz: midiNote === null ? null : 440 * 2 ** ((midiNote - 69) / 12), quiet };
    });
  }

  // ──── What happens by itself ────

  plug(devices: readonly string[], speakers: readonly OutputOption[] = this.speakers): void {
    this.devices = devices;
    this.speakers = speakers;
    this.#tested = this.#tested.filter(id => this.devices.includes(this.#player(id).mic?.deviceId ?? ''));
    this.#tell({});
  }

  setNotes(notes: FakeDesk['notes']): void {
    this.notes = notes;
    this.#tell({});
  }

  setInSong(inSong: boolean): void {
    if (inSong) this.#tested = [];
    this.#tell({ input: { inSong }, output: { syncTestBlocked: inSong ? 'Not while a song is running' : null }, djMic: inSong ? { on: false } : {} });
  }

  blockSyncTest(reason: string | null): void {
    this.#tell({ output: { syncTestBlocked: reason } });
  }

  // ──── Commands ────

  chooseOutput = (channel: 'Game' | 'Preview', key: string) => this.#do(`chooseOutput ${channel} ${key}`, () => {
    const label = this.speakers.find(option => option.key === key)!.label;
    const chosen = { key, name: label, gain: 0.8 };
    this.#tell({ output: channel === 'Game' ? { game: chosen, gameName: label, latencyMs: 0 } : { preview: chosen } });
    if (channel === 'Game') this.#players(player => ({ ...player, calibrated: false }));
  });

  setLatency = (ms: number) => this.#do(`setLatency ${ms}`, () => this.#tell({ output: { latencyMs: ms } }));
  startSyncTest = () => this.#do('startSyncTest', () => this.#tell({ output: { syncTestRuns: true } }));
  stopSyncTest = () => this.#do('stopSyncTest', () => this.#tell({ output: { syncTestRuns: false } }));

  refreshDevices = () => this.#do('refreshDevices', () => {
    if (this.#tested.length) throw new Error('Stop the mic test before refreshing devices');
    this.#tell({});
  });

  setMic = (id: number, mic: Mic | null) => this.#do(`setMic ${id} ${mic ? `${mic.deviceId} ${mic.side}` : '-'}`, () => {
    if (!mic) this.#tested = this.#tested.filter(one => one !== id);
    this.#player1(id, { mic, calibrated: false });
  });

  setInputGain = (id: number, db: number) => this.#do(`setInputGain ${id} ${db}`, () => this.#player1(id, { inputGainDb: db }));
  setGate = (id: number, db: number) => this.#do(`setGate ${id} ${db}`, () => this.#player1(id, { gateDb: db }));
  setMixGain = (id: number, gain: number) => this.#do(`setMixGain ${id} ${gain}`, () => this.#player1(id, { mixGain: gain }));
  setDifficulty = (id: number, difficulty: 'Easy' | 'Medium' | 'Hard') => this.#do(`setDifficulty ${id} ${difficulty}`, () => this.#player1(id, { difficulty }));

  setMixMuted = (id: number, muted: boolean) => this.#do(`setMixMuted ${id} ${muted}`, () => this.#player1(id, { mixMuted: muted }));
  setVolume = async (gain: number) => this.#tell({ output: { game: { ...this.#view.output.game, gain } } });
  setPreviewVolume = async (gain: number) => this.#tell({ output: { preview: { ...this.#view.output.preview, gain } } });

  testMics = (ids: readonly number[]) => this.#do(`testMics ${ids.join()}`, () => {
    this.#tested = this.cannotOpen ? [] : ids;
    this.#tell({ input: { status: this.cannotOpen ? 'Could not open the microphone (see log)' : '' } });
    this.cannotOpen = false;
  });

  stopTests = () => this.#do('stopTests', () => {
    this.#tested = [];
    this.#tell({ input: { status: '' }, djMic: this.#byTest ? { on: false } : {} });
    this.#byTest = false;
  });

  calibrate = (id: number) => this.#do(`calibrate ${id}`, async () => {
    const player = this.#player(id);
    if (!player.mic) throw new Error('Bind a mic to calibrate');
    this.#stopped = false;
    const tested = this.#tested;
    this.#tested = [];
    const step = (calibration: CalibrationView | null) => this.#tell({ input: { calibration } });
    step({ playerId: id, running: true, text: `Calibrating ${player.name}: 5 tones on the game speakers — hold the mic in front of them`, trialsMs: [] });
    const trials: number[] = [];
    for (const ms of [208, 214, 211, 219, 210]) {
      await this.#wait(1200);
      if (this.#stopped) break;
      if (this.hearsNothing) continue;
      trials.push(ms);
      step({ playerId: id, running: true, text: `Calibrating ${player.name}: ${ms} ms…`, trialsMs: [...trials] });
    }
    this.#tested = tested;
    if (this.#stopped) return step(null);
    if (this.hearsNothing) {
      this.hearsNothing = false;
      return step({ playerId: id, running: false, text: 'No tone was heard: hold the mic closer to the speakers and try again', trialsMs: [] });
    }
    this.#player1(id, { calibrated: true, micDelayMs: 211 });
    step({ playerId: id, running: false, text: `${player.name}: 211 ms total, mic delay 211 ms (trials ${trials.join(', ')})`, trialsMs: trials });
  });

  stopCalibration = () => this.#do('stopCalibration', () => void (this.#stopped = true));

  setDjMic = (mic: Mic | null) => this.#do(`setDjMic ${mic ? `${mic.deviceId} ${mic.side}` : '-'}`, () => this.#tell({ djMic: { mic, on: false } }));
  setDjMicGain = (db: number) => this.#do(`setDjMicGain ${db}`, () => this.#tell({ djMic: { inputGainDb: db } }));
  setDjMicGate = (db: number) => this.#do(`setDjMicGate ${db}`, () => this.#tell({ djMic: { gateDb: db } }));
  setDjMicVolume = (volume: number) => this.#do(`setDjMicVolume ${volume}`, () => this.#tell({ djMic: { volume } }));

  toggleDjMic = (byTest: boolean) => this.#do(`toggleDjMic ${byTest}`, async () => {
    const on = !this.#view.djMic.on;
    this.#byTest = on && byTest;
    if (on) {
      this.#tell({ djMic: { connecting: true } });
      await this.#wait(400);
    }
    this.#tell({ djMic: { on, connecting: false } });
  });

  // ──── The view ────

  async #do(call: string, change: () => void | Promise<void>): Promise<void> {
    this.calls.push(call);
    if (this.delayMs) await this.#wait(this.delayMs);
    const { refuses } = this;
    this.refuses = null;
    if (refuses) throw new Error(refuses);
    await change();
  }

  #player(id: number): PlayerView {
    return this.#view.input.players.find(player => player.id === id)!;
  }

  #player1(id: number, change: Partial<PlayerView>): void {
    this.#players(player => (player.id === id ? { ...player, ...change } : player));
  }

  #players(change: (player: PlayerView) => PlayerView): void {
    this.#tell({ input: { players: this.#view.input.players.map(change) } });
  }

  #options(): MicOption[] {
    return this.devices.flatMap(deviceId => (['Left', 'Right', 'Mono'] as const).map(side => ({ mic: { deviceId, side }, label: `${deviceId} — ${SIDES[side]}`, usedBy: null, note: this.notes[deviceId]?.text ?? null })));
  }

  #tell(change: { input?: Partial<AudioView['input']>; output?: Partial<AudioView['output']>; djMic?: Partial<DjMicView> }): void {
    const { input, output, djMic, revision } = this.#view;
    const all = this.#options();
    const players = change.input?.players ?? input.players;
    const withChosen = (options: MicOption[], mic: Mic | null): MicOption[] => (mic && !options.some(option => same(option.mic, mic))
      ? [...options, { mic, label: `${mic.deviceId} — ${mic.side} (not connected)`, usedBy: null, note: null }] : options);
    const dj = { ...djMic, ...change.djMic };
    const inSong = change.input?.inSong ?? input.inSong;
    this.#view = {
      revision: revision + 1,
      input: {
        ...input, ...change.input,
        players: players.map(player => ({
          ...player,
          micNote: this.notes[player.mic?.deviceId ?? '']?.text ?? null,
          micBlocked: !!this.notes[player.mic?.deviceId ?? '']?.blocked,
          open: !!player.mic && this.#tested.includes(player.id),
          micOptions: withChosen(all.map(option => ({ ...option, usedBy: players.find(other => other.id !== player.id && collide(other.mic, option.mic))?.name ?? null })), player.mic),
        })),
      },
      output: { ...output, ...change.output, options: this.speakers },
      djMic: { ...dj, micOptions: withChosen(all, dj.mic), canTurnOn: !!dj.mic && !inSong },
    };
    for (const listener of this.#listeners) listener(this.#view);
  }
}

/** Windows that only pretend: the app's side of the Game Displays panel. */
export class FakeDisplays implements DisplaysHost {
  readonly calls: string[] = [];
  #view: DisplaysView = {
    revision: 1, screenCount: 2, singleScreenMode: 'Automatic', isSingleScreen: false,
    displays: [
      { id: 'Beamer1', isOpen: false, isFullscreen: false, screen: null, playerIds: [1, 2] }, { id: 'Beamer2', isOpen: false, isFullscreen: false, screen: null, playerIds: [3] },
    ],
  };
  #inSong = false;
  #listeners = new Set<(view: DisplaysView) => void>();

  get view(): DisplaysView {
    return this.#view;
  }

  onView(listener: (view: DisplaysView) => void): () => void {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  }

  plug(screenCount: number): void {
    this.#tell({ screenCount });
  }

  setInSong(inSong: boolean): void {
    this.#inSong = inSong;
    this.#tell({});
  }

  setSingleScreenMode = async (mode: SingleScreenMode) => {
    this.calls.push(`setSingleScreenMode ${mode}`);
    this.#tell({ singleScreenMode: mode });
  };

  openDisplay = async (id: DisplayId) => {
    this.calls.push(`openDisplay ${id}`);
    this.#display(id, { isOpen: true, screen: id === 'Beamer1' ? 'BenQ MX525 · 1920×1080' : 'DELL U2720Q · 3840×2160 — same screen as Ultrastar DJ' });
  };

  closeDisplay = async (id: DisplayId) => {
    this.calls.push(`closeDisplay ${id}`);
    this.#display(id, { isOpen: false, isFullscreen: false, screen: null });
  };

  setFullscreen = async (id: DisplayId, isFullscreen: boolean) => {
    this.calls.push(`setFullscreen ${id} ${isFullscreen}`);
    this.#display(id, { isFullscreen });
  };

  assignPlayer = async (playerId: number, display: DisplayId | null) => {
    this.calls.push(`assignPlayer ${playerId} ${display ?? '-'}`);
    this.#tell({
      displays: this.#view.displays.map(one => {
        const others = one.playerIds.filter(id => id !== playerId);
        return { ...one, playerIds: one.id === display ? [...others, playerId].sort() : others };
      }),
    });
  };

  #display(id: DisplayId, change: Partial<DisplayView>): void {
    this.#tell({ displays: this.#view.displays.map(one => (one.id === id ? { ...one, ...change } : one)) });
  }

  #tell(change: Partial<DisplaysView>): void {
    let view = { ...this.#view, ...change, revision: this.#view.revision + 1 };
    // The windows close when the setup changes, and it never changes under a song
    if (!this.#inSong && waitsForSongEnd(view)) {
      view = { ...view, isSingleScreen: !view.isSingleScreen, displays: view.displays.map(one => ({ ...one, isOpen: false, isFullscreen: false, screen: null })) };
    }
    this.#view = view;
    for (const listener of this.#listeners) listener(view);
  }
}
