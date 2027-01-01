/**
 * `EditorAudio` and `EditorVoices` by the Rust core (crates/uk-app, module `editor_audio`). The app hands in how it calls the core,
 * so nothing here needs Tauri:
 *
 *     import { Channel, invoke } from '@tauri-apps/api/core';
 *     const audio = coreAudio({ invoke, channel: listener => Object.assign(new Channel(), { onmessage: listener }) });
 */
import type { Peaks, PitchTrack } from '@uk/editor-view';
import type {
  Addresses, AudioPlan, EditorSound, Microphone, MicrophoneMessage, Mix, MixSource, PlaybackMessage, SongRange, Source,
} from './audio.ts';

export interface Core {
  /** Bytes come as an ArrayBuffer. A refusal rejects with a text for the user. */
  invoke<T>(command: string, args?: Record<string, unknown>): Promise<T>;
  /** What to hand to a command that tells something again and again. */
  channel(listener: (message: CoreMessage) => void): unknown;
}

/** `atMs` and `jumpAtMs` by the core's clock. */
export type CoreMessage = ({ readonly type: 'playback' } & PlaybackMessage) | ({ readonly type: 'microphone' } & MicrophoneMessage);

/** What the core does at once. */
type Command =
  | { readonly type: 'play' | 'pause' }
  | { readonly type: 'seek'; readonly ms: number }
  | { readonly type: 'scrub'; readonly ms: number | null }
  | { readonly type: 'loop'; readonly loop: SongRange | null }
  | { readonly type: 'speed'; readonly speed: number }
  | { readonly type: 'mix'; readonly mix: Mix }
  | { readonly type: 'plan'; readonly plan: AudioPlan }
  | { readonly type: 'tone'; readonly pitch: number | null; readonly lengthMs: number | null };

const PINGS = 20;

/** `now`: the page's clock. */
export function coreAudio({ invoke, channel }: Core, now: () => number = () => performance.now()): EditorSound {
  const playback = new Set<(message: PlaybackMessage) => void>();
  const microphone = new Set<(message: MicrophoneMessage) => void>();
  /** The page's time minus the core's. */
  let offsetMs = 0;
  let listening: Promise<void> | null = null;

  const hear = (message: CoreMessage): void => {
    if (message.type === 'playback') {
      const { type: _, ...said } = message;
      const here = { ...said, atMs: said.atMs + offsetMs, jumpAtMs: said.jumpAtMs + offsetMs };
      playback.forEach(listener => listener(here));
    } else {
      const { type: _, ...said } = message;
      microphone.forEach(listener => listener(said));
    }
  };
  const listen = (): Promise<void> => (listening ??= invoke<void>('editor_listen', { channel: channel(hear) }).catch(error => {
    listening = null;
    throw error;
  }));

  /** The quickest answer tells best what the core's clock said when. */
  const compareClocks = async (): Promise<void> => {
    let quickest = Infinity;
    for (let i = 0; i < PINGS; i++) {
      const asked = now();
      const core = await invoke<number>('core_now_ms');
      const took = now() - asked;
      if (took < quickest) [quickest, offsetMs] = [took, asked + took / 2 - core];
    }
  };

  // Calls can overtake each other on the way to the core: each waits until the one before is there
  let last: Promise<unknown> = Promise.resolve();
  const inOrder = <T>(call: () => Promise<T>): Promise<T> => {
    const answer = last.then(call);
    last = answer.catch(() => {});
    return answer;
  };
  const send = (command: Command): Promise<void> => inOrder(() => invoke<void>('editor_send', { command }));
  const numbers = async (command: string, source: MixSource): Promise<Float32Array> => new Float32Array(await invoke<ArrayBuffer>(command, { source }));
  const pitches = async (command: string, source: Source): Promise<PitchTrack> => {
    const row = await numbers(command, source);
    const count = (row.length - 1) / 2;
    return { stepMs: row[0]!, timesMs: row.subarray(1, 1 + count), pitches: row.subarray(1 + count) };
  };
  const listenTo = <T>(listeners: Set<T>, listener: T) => {
    listeners.add(listener);
    return () => void listeners.delete(listener);
  };

  return {
    open: ({ addresses }: { addresses: Addresses }) => inOrder(async () => {
      await listen();
      await compareClocks();
      return invoke<{ durationMs: number }>('editor_open', { addresses });
    }),
    close: () => inOrder(() => invoke<void>('editor_close')),
    onMessage: listener => listenTo(playback, listener),

    play: () => send({ type: 'play' }),
    pause: () => send({ type: 'pause' }),
    seek: ms => send({ type: 'seek', ms }),
    setLoop: loop => send({ type: 'loop', loop }),
    setSpeed: speed => send({ type: 'speed', speed }),
    setMix: mix => send({ type: 'mix', mix }),
    setPlan: plan => send({ type: 'plan', plan }),
    scrub: ms => send({ type: 'scrub', ms }),
    tone: (pitch, lengthMs) => send({ type: 'tone', pitch, lengthMs: lengthMs ?? null }),

    // These take their time: what the user does meanwhile doesn't wait for them
    peaks: async (source): Promise<Peaks> => {
      const row = await numbers('editor_peaks', source);
      return { perSecond: row[0]!, values: row.subarray(1) };
    },
    reload: (source, address) => invoke<void>('editor_reload', { source, address }),

    pitchLine: source => pitches('editor_pitch_line', source),
    vocalTrace: source => pitches('editor_vocal_trace', source),
    microphones: () => invoke<Microphone[]>('editor_microphones'),
    openMicrophone: async (id, gain) => {
      await listen();
      await invoke<void>('editor_open_microphone', { id, gain });
    },
    setGain: gain => invoke<void>('editor_set_gain', { gain }),
    closeMicrophone: () => invoke<void>('editor_close_microphone'),
    onMicrophone: listener => listenTo(microphone, listener),
    record: async (passage, leadInMs, speed) => {
      const wav = await invoke<ArrayBuffer>('editor_record', { passage, leadInMs, speed });
      return wav.byteLength ? new Blob([wav], { type: 'audio/wav' }) : null;
    },
    stopRecording: ({ keep }) => invoke<void>('editor_stop_recording', { keep }),
    playTake: play => invoke<void>('editor_play_take', { play }),
  };
}
