/** Microphones and outputs, as the core has them, and what their panels can do. */
import type { MicrophonesHost, SoundHost } from "../../../../packages/sofa/src/settings-host";
import type { AudioView_Serialize as AudioView } from "../bindings";

type AudioInputHost = Pick<
  MicrophonesHost,
  | "setMic"
  | "setInputGain"
  | "setGate"
  | "setMixGain"
  | "testMics"
  | "stopTests"
  | "refreshDevices"
  | "calibrate"
  | "stopCalibration"
  | "onMeters"
>;
type AudioOutputHost = Pick<SoundHost, "setLatency" | "startSyncTest" | "stopSyncTest" | "refreshDevices">;
import { createSignal, flush } from "solid-js";
import { attempt, hostOf } from "../app-state";
import { commands, events } from "../bindings";
import { onLevels } from "./levels";

/** undefined: the app runs without sound; `noSound` says why. */
const [audio, setAudio] = createSignal<AudioView | undefined>(undefined);
const [noSound, setNoSound] = createSignal<string | undefined>(undefined);
export { audio, noSound };

function show(next: AudioView) {
  // Answers can overtake each other
  if (next.revision < (audio()?.revision ?? -1)) return;
  setAudio(next);
  flush();
}

export async function startAudio() {
  await events.audioChanged.listen(({ payload }) => show(payload));
  try {
    show(await commands.audioView());
  } catch (error) {
    setNoSound(String(error));
  }
}

export const outputHost = hostOf<AudioOutputHost>({
  setLatency: commands.setOutputLatency,
  startSyncTest: commands.startSyncTest,
  stopSyncTest: commands.stopSyncTest,
  refreshDevices: commands.refreshDevices,
});

export const inputHost = hostOf<AudioInputHost>({
  setMic: commands.setMic,
  setInputGain: (id, db) => commands.turnPlayerKnob(id, "InputGainDb", db),
  setGate: (id, db) => commands.turnPlayerKnob(id, "GateDb", db),
  setMixGain: (id, gain) => commands.turnPlayerKnob(id, "MixGain", gain),
  testMics: (ids) => commands.testMics([...ids]),
  stopTests: commands.stopMicTests,
  refreshDevices: commands.refreshDevices,
  calibrate: commands.calibrate,
  stopCalibration: commands.stopCalibration,
  onMeters: (listener) => onLevels(({ mics }) => listener(mics)),
});

/** Asked again when the language changes: some of it are sentences. */
export const lookAtAudio = () => attempt(commands.audioView().then(show));
