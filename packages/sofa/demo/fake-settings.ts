/** A core that only pretends, set up as the drawing (docs/ui/tv-settings.html): it answers after a moment, changes its views, and "hears" made-up singers. */
import type { Difficulty, Meter, Mic, MicOption } from '../src/audio-host.ts';
import type {
  MicColor, MicDevice, MicMark, MicView, MicrophonesHost, MicrophonesView, SoundHost, SoundView, StartWhen, VolumeKey,
} from '../src/settings-host.ts';

const DEVICES: readonly MicDevice[] = [
  { deviceId: 'usb-a', label: 'Receiver A', stereo: true },
  { deviceId: 'usb-b', label: 'Receiver B', stereo: true },
  { deviceId: 'webcam', label: 'Webcam microphone', stereo: false },
];
const OUTPUTS = [
  { key: 'hdmi4|0', label: 'HDMI 4 — TV' },
  { key: 'speakers|0', label: 'Built-in speakers' },
  { key: 'bt|0', label: 'Bluetooth speaker' },
];
const SIDE_LABELS = { Left: 'Left', Right: 'Right', Mono: 'Mono' } as const;

interface Plan { readonly name: string; readonly color: MicColor; readonly mark: MicMark; readonly mic: Mic | null; readonly gain: number; readonly gate: number; readonly delay: number; readonly calibrated: boolean }
const PLANS: readonly Plan[] = [
  { name: 'Blue', color: 'blue', mark: 'plain', mic: { deviceId: 'usb-a', side: 'Left' }, gain: 6, gate: -42, delay: 38, calibrated: true },
  { name: 'Red', color: 'red', mark: 'plain', mic: { deviceId: 'usb-a', side: 'Right' }, gain: 4.5, gate: -42, delay: 38, calibrated: true },
  { name: 'Blue, taped', color: 'blue', mark: 'striped', mic: { deviceId: 'usb-b', side: 'Left' }, gain: 9, gate: -38, delay: 41, calibrated: true },
  { name: 'Red, taped', color: 'red', mark: 'striped', mic: { deviceId: 'usb-b', side: 'Right' }, gain: 7.5, gate: -40, delay: 45, calibrated: false },
];
/** What the made-up singers sing: the drawing's moment. */
const HEARD: Readonly<Record<number, { readonly level: number; readonly midiNote: number | null; readonly gated: boolean }>> = {
  1: { level: 0.24, midiNote: 57, gated: false },
  2: { level: 0.0013, midiNote: null, gated: true },
  4: { level: 0.12, midiNote: 54, gated: false },
};

export class FakeSettings implements MicrophonesHost, SoundHost {
  readonly calls: string[] = [];
  /** The microphones whose receiver hears nothing of them: switched off, or out of reach. */
  missing = new Set([3]);
  /** The next command is refused with this. */
  refuses: string | null = null;
  closed = 0;
  #mics: MicrophonesView;
  #sound: SoundView;
  #micListeners = new Set<(view: MicrophonesView) => void>();
  #soundListeners = new Set<(view: SoundView) => void>();
  #meters = new Set<(meters: readonly Meter[]) => void>();
  #tested: readonly number[] = [];
  readonly #wait: (ms: number) => Promise<void>;

  constructor(wait: (ms: number) => Promise<void> = ms => new Promise(done => setTimeout(done, ms))) {
    this.#wait = wait;
    const mics = PLANS.map((plan, index): MicView => ({
      id: index + 1, micName: plan.name, color: plan.color, mark: plan.mark, active: true, difficulty: 'Medium', mic: plan.mic, micNote: null, micBlocked: false,
      micOptions: [], inputGainDb: plan.gain, gateDb: plan.gate, mixGain: 0.55, mixMuted: false, micDelayMs: plan.delay, calibrated: plan.calibrated, open: false,
      connected: true, deviceLabel: '', offTonight: false,
    }));
    this.#mics = {
      revision: 1, mics, devices: DEVICES, outputName: 'HDMI 4', status: '', calibration: null, heardId: null, inSong: false, defaultDifficulty: 'Medium', voicesVolume: 0.55,
      startWhen: 'AllHeard', askNewMic: true, canAdd: true,
    };
    this.#sound = {
      revision: 1, options: OUTPUTS, output: { key: 'hdmi4|0', name: 'HDMI 4 (TV)', gain: 0.7, playingKey: 'hdmi4|0', note: null },
      channels: { options: [{ key: '0', label: 'Ch 1–2' }, { key: '2', label: 'Ch 3–4' }], key: '0' }, latencyMs: 120, syncTestRuns: false, syncTestBlocked: null,
      holdPicture: false, volumes: { master: 0.7, music: 0.8, vocals: 0.35, voices: 0.55, between: 0.4 },
      micDelays: { calibrated: 3, estimated: 1 },
    };
    this.#tellMics({});
  }

  get micsView(): MicrophonesView {
    return this.#mics;
  }

  get soundView(): SoundView {
    return this.#sound;
  }

  onMics(listener: (view: MicrophonesView) => void): () => void {
    this.#micListeners.add(listener);
    return () => this.#micListeners.delete(listener);
  }

  onSound(listener: (view: SoundView) => void): () => void {
    this.#soundListeners.add(listener);
    return () => this.#soundListeners.delete(listener);
  }

  onMeters = (listener: (meters: readonly Meter[]) => void): (() => void) => {
    this.#meters.add(listener);
    return () => this.#meters.delete(listener);
  };

  /** What the tested microphones hear at this moment; `still`: always the drawing's. */
  hear(nowMs: number, still = false): void {
    const wobble = (id: number) => (still ? 1 : 0.75 + 0.25 * Math.sin(nowMs / 140 + id));
    const meters = this.#tested.map((playerId): Meter => {
      const heard = HEARD[playerId] ?? { level: 0.0005, midiNote: null, gated: true };
      const note = heard.midiNote === null || still ? heard.midiNote : heard.midiNote + Math.round(Math.sin(nowMs / 900 + playerId));
      return { playerId, level: heard.level * wobble(playerId), gated: heard.gated, midiNote: note, frequencyHz: note === null ? null : 440 * 2 ** ((note - 69) / 12), quiet: 'None' };
    });
    for (const listener of this.#meters) listener(meters);
  }

  /** A microphone goes away, or comes back. */
  reach(playerId: number, isThere: boolean): void {
    if (isThere) this.missing.delete(playerId);
    else this.missing.add(playerId);
    this.#tellMics({});
  }

  close(): void {
    this.closed++;
    this.calls.push('close');
  }

  // ── Microphones ──

  async setMic(playerId: number, mic: Mic | null) {
    await this.#answer(`setMic ${playerId} ${mic ? `${mic.deviceId} ${mic.side}` : 'none'}`);
    this.#mic(playerId, { mic, calibrated: false });
  }
  async setInputGain(playerId: number, db: number) {
    await this.#answer(`setInputGain ${playerId} ${db}`);
    this.#mic(playerId, { inputGainDb: db });
  }
  async setGate(playerId: number, db: number) {
    await this.#answer(`setGate ${playerId} ${db}`);
    this.#mic(playerId, { gateDb: db });
  }
  async setMixGain(playerId: number, gain: number) {
    await this.#answer(`setMixGain ${playerId} ${Number(gain.toFixed(3))}`);
    this.#mic(playerId, { mixGain: gain });
  }
  async setMicDelay(playerId: number, ms: number) {
    await this.#answer(`setMicDelay ${playerId} ${ms}`);
    this.#mic(playerId, { micDelayMs: ms });
  }
  async testMics(playerIds: readonly number[]) {
    await this.#answer(`testMics ${playerIds.join(',') || '–'}`);
    this.#tested = playerIds;
    this.#tellMics({});
  }
  async stopTests() {
    await this.#answer('stopTests');
    this.#tested = [];
    this.#tellMics({ heardId: null });
  }
  async setHeard(playerId: number | null) {
    await this.#answer(`setHeard ${playerId ?? 'none'}`);
    this.#tellMics({ heardId: playerId });
  }
  async refreshDevices() {
    await this.#answer('refreshDevices');
  }
  async calibrate(playerId: number) {
    await this.#answer(`calibrate ${playerId}`);
    this.#tellMics({ calibration: { playerId, running: true, text: 'Listening for tone 1 of 5…', trialsMs: [] } });
    await this.#wait(1500);
    if (!this.#mics.calibration?.running) return;
    this.#mic(playerId, { calibrated: true, micDelayMs: 43 });
    this.#tellMics({ calibration: { playerId, running: false, text: 'Measured 43 ms from 5 tones.', trialsMs: [42, 43, 43, 44, 43] } });
  }
  async calibrateAll() {
    await this.#answer('calibrateAll');
    const all = this.#mics.mics.filter(mic => mic.connected && !mic.offTonight);
    for (const [i, { id }] of all.entries()) {
      const step = { at: i + 1, of: all.length };
      this.#tellMics({ calibration: { playerId: id, running: true, text: 'Listening for tone 1 of 5…', trialsMs: [], step } });
      await this.#wait(1500);
      if (!this.#mics.calibration?.running) return;
      this.#mic(id, { calibrated: true, micDelayMs: 43 });
      this.#tellMics({ calibration: { playerId: id, running: false, text: 'Measured 43 ms from 5 tones.', trialsMs: [42, 43, 43, 44, 43], step } });
    }
  }
  async stopCalibration() {
    await this.#answer('stopCalibration');
    const playerId = this.#mics.calibration?.playerId ?? 0;
    this.#tellMics({ calibration: { playerId, running: false, text: 'Stopped.', trialsMs: [] } });
  }
  async setMicName(playerId: number, name: string) {
    await this.#answer(`setMicName ${playerId} ${name}`);
    this.#mic(playerId, { micName: name });
  }
  async setColor(playerId: number, color: MicColor) {
    await this.#answer(`setColor ${playerId} ${color}`);
    this.#mic(playerId, { color });
  }
  async setMark(playerId: number, mark: MicMark) {
    await this.#answer(`setMark ${playerId} ${mark}`);
    this.#mic(playerId, { mark });
  }
  async setOffTonight(playerId: number, off: boolean) {
    await this.#answer(`setOffTonight ${playerId} ${off}`);
    this.#mic(playerId, { offTonight: off });
  }
  async addMic() {
    await this.#answer('addMic');
    const { mics } = this.#mics;
    const id = mics.at(-1)!.id + 1;
    const color = (['purple', 'orange', 'teal', 'white'] as const)[id - 5] ?? 'blue';
    this.#tellMics({ mics: [...mics, { ...mics[0]!, id, micName: `Microphone ${id}`, color, mark: 'plain', mic: null, calibrated: false }] });
    return id;
  }
  async forget(playerId: number) {
    await this.#answer(`forget ${playerId}`);
    this.#tellMics({ mics: this.#mics.mics.filter(mic => mic.id !== playerId) });
  }
  async setDefaultDifficulty(difficulty: Difficulty) {
    await this.#answer(`setDefaultDifficulty ${difficulty}`);
    this.#tellMics({ defaultDifficulty: difficulty });
  }
  async setVoicesVolume(gain: number) {
    await this.#answer(`setVoicesVolume ${gain}`);
    this.#tellMics({ voicesVolume: gain });
    this.#tellSound({ volumes: { ...this.#sound.volumes, voices: gain } });
  }
  async copyLoudness(fromPlayerId: number) {
    await this.#answer(`copyLoudness ${fromPlayerId}`);
    const from = this.#mics.mics.find(mic => mic.id === fromPlayerId)!;
    this.#tellMics({ mics: this.#mics.mics.map(mic => ({ ...mic, inputGainDb: from.inputGainDb, gateDb: from.gateDb })) });
  }
  async setStartWhen(when: StartWhen) {
    await this.#answer(`setStartWhen ${when}`);
    this.#tellMics({ startWhen: when });
  }
  async setAskNewMic(on: boolean) {
    await this.#answer(`setAskNewMic ${on}`);
    this.#tellMics({ askNewMic: on });
  }

  // ── Sound and timing ──

  async chooseOutput(key: string) {
    await this.#answer(`chooseOutput ${key}`);
    const label = OUTPUTS.find(option => option.key === key)!.label;
    this.#tellSound({ output: { ...this.#sound.output, key, name: label, playingKey: key }, channels: key.startsWith('hdmi') ? this.#sound.channels : null });
  }
  async chooseChannels(key: string) {
    await this.#answer(`chooseChannels ${key}`);
    if (this.#sound.channels) this.#tellSound({ channels: { ...this.#sound.channels, key } });
  }
  async setLatency(ms: number) {
    await this.#answer(`setLatency ${ms}`);
    this.#tellSound({ latencyMs: ms });
  }
  async startSyncTest() {
    await this.#answer('startSyncTest');
    this.#tellSound({ syncTestRuns: true });
  }
  async stopSyncTest() {
    await this.#answer('stopSyncTest');
    this.#tellSound({ syncTestRuns: false });
  }
  async setVolume(which: VolumeKey, gain: number) {
    await this.#answer(`setVolume ${which} ${gain}`);
    this.#tellSound({ volumes: { ...this.#sound.volumes, [which]: gain } });
    if (which === 'voices') this.#tellMics({ voicesVolume: gain });
  }
  async setHoldPicture(on: boolean) {
    await this.#answer(`setHoldPicture ${on}`);
    this.#tellSound({ holdPicture: on });
  }

  async #answer(call: string): Promise<void> {
    this.calls.push(call);
    await this.#wait(40);
    const refused = this.refuses;
    this.refuses = null;
    if (refused) throw new Error(refused);
  }

  #mic(playerId: number, change: Partial<MicView>): void {
    this.#tellMics({ mics: this.#mics.mics.map(mic => (mic.id === playerId ? { ...mic, ...change } : mic)) });
  }

  /** Who holds which side, and what is plugged in, follow from the microphones. */
  #tellMics(change: Partial<MicrophonesView>): void {
    const next = { ...this.#mics, ...change };
    const options: MicOption[] = DEVICES.flatMap(device => (device.stereo ? (['Left', 'Right', 'Mono'] as const) : (['Mono'] as const)).map(side => ({
      mic: { deviceId: device.deviceId, side }, label: `${device.label} — ${SIDE_LABELS[side]}`, usedBy: null, note: null,
    })));
    const mics = next.mics.map(mic => {
      const device = DEVICES.find(one => one.deviceId === mic.mic?.deviceId);
      const connected = !!mic.mic && !this.missing.has(mic.id);
      const micOptions = options.map(option => ({
        ...option,
        usedBy: next.mics.find(other => other.id !== mic.id && other.mic?.deviceId === option.mic.deviceId && (other.mic.side === option.mic.side || other.mic.side === 'Mono' || option.mic.side === 'Mono'))?.micName ?? null,
      }));
      const open = this.#tested.includes(mic.id);
      return { ...mic, micOptions, connected, open, deviceLabel: device && mic.mic ? `${device.label} — ${SIDE_LABELS[mic.mic.side]}` : '' };
    });
    const estimated = mics.filter(mic => mic.mic && !mic.calibrated).length;
    this.#mics = { ...next, mics, canAdd: mics.length < 8 && mics.every(mic => mic.mic), revision: this.#mics.revision + 1 };
    if (this.#sound) this.#tellSound({ micDelays: { calibrated: mics.filter(mic => mic.mic && mic.calibrated).length, estimated } });
    for (const listener of this.#micListeners) listener(this.#mics);
  }

  #tellSound(change: Partial<SoundView>): void {
    this.#sound = { ...this.#sound, ...change, revision: this.#sound.revision + 1 };
    for (const listener of this.#soundListeners) listener(this.#sound);
  }
}
