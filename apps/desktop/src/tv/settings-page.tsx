import { createSignal, createEffect, Show } from "solid-js";
import {
  SettingsPlace,
  type MicColor,
  type MicMark,
  type MicrophonesHost,
  type MicrophonesView,
  type SoundHost,
  type SoundView,
  type VolumeKey,
  type GameHost,
} from "@uk/sofa";
import { atFootEnd } from "../shell/places";
import { t } from "../texts";
import { info, setAboutOpen, attempt, hostOf, changeSettings, openSettings, page, settings, target } from "../app-state";
import { commands as c, type Difficulty, type LyricsHiding } from "../bindings";
import { party } from "../party/state";
import { audio, inputHost, outputHost, noSound } from "../sound/audio";
import { Dialog } from "../ui/dialog";
import "../../../../crates/uk-songbook/pages/sofa/mic-check.js";
import "../../../../crates/uk-songbook/pages/sofa/mic-check.css";
import { otherSettings } from "./other-settings";

declare global {
  function mountMicCheck(
    root: HTMLElement, player: number, request: (data: object) => Promise<unknown>, translate: typeof t, close: () => void,
  ): () => void;
}

const HIDING: LyricsHiding[] = ["None", "LastWord", "EveryThirdWord", "EveryOtherWord", "AllButFirstWord", "All"];
const keys: Record<VolumeKey, string> = {
  master: "vol_all",
  music: "vol_music",
  vocals: "vol_original",
  voices: "vol_voices",
  between: "room_between",
};
interface State {
  players: { id: number; connected: boolean; name: string; color: MicColor; mark: MicMark }[];
  heard: number | null;
  defaults: {
    difficulty: Difficulty;
    manualStart: boolean;
    askNewMic: boolean;
    holdPicture: boolean;
    voices: number;
    music: number;
    vocals: number;
    between: number;
  };
  between: boolean;
  notes: boolean;
  points: boolean;
  speed: boolean;
  hiding: number;
}
export function RoomWindow() {
  if (info()?.can_update || info()?.development) {
    atFootEnd(() => <button type="button" class="pill" data-do="about" onClick={() => setAboutOpen(true)}>{t("about.title")}</button>);
  }
  const [state, show] = createSignal<State>();
  let revision = 0;
  const read = async (request: object = { action: "read" }) => {
    const n = ++revision;
    const data = await c.roomSettings(JSON.stringify(request));
    if (n === revision) show(JSON.parse(data) as State);
  };
  const edit = (page: string, id: string, value: unknown) => read({ action: "change", page, id, value });
  const mic = (id: number, key: string, value: unknown) => edit("microphones", id + "." + key, value);
  const setVolume = (key: VolumeKey, v: number) => edit("sound", keys[key], Math.round(100 * v));
  createEffect(
    () => [audio()?.revision, party().revision],
    () => {
      void attempt(read());
    },
  );
  const other = otherSettings();
  const get = () => state()!;
  const microphones = (): MicrophonesView => {
    const current = audio();
    if (!current)
      return {
        revision: 0,
        mics: [],
        devices: [],
        outputName: "",
        status: noSound() ?? "",
        calibration: null,
        heardId: null,
        inSong: true,
        defaultDifficulty: get().defaults.difficulty,
        voicesVolume: 0,
        startWhen: "StartPressed",
        askNewMic: false,
        canAdd: false,
      };
    const { revision, input, output } = current;
    const { defaults, players, heard } = get();
    // An unplugged choice is appended only to its own slot's options.
    const live =
      input.players[0]?.micOptions.filter((o) =>
        input.players.every((p) => p.micOptions.some((m) => m.mic.deviceId === o.mic.deviceId && m.mic.side === o.mic.side)),
      ) ?? [];
    const devices = Array.from(new Set(input.players.flatMap((p) => p.micOptions.map((o) => o.mic.deviceId)))).map(
      (deviceId) => ({
        deviceId,
        label: deviceId,
        stereo: live.some((o) => o.mic.deviceId === deviceId && o.mic.side === "Left"),
      }),
    );
    const mics = input.players.flatMap((p) => {
      const slot = players.find((s) => s.id === p.id);
      // Just added: its settings are being read.
      if (!slot) return [];
      const deviceLabel = p.mic?.deviceId ?? "";
      return {
        ...p,
        micName: slot.name,
        color: slot.color,
        mark: slot.mark,
        offTonight: !p.active,
        deviceLabel,
        connected: slot.connected || p.open,
      };
    });
    return {
      ...input,
      revision,
      mics,
      devices,
      outputName: output.gameName,
      heardId: heard,
      defaultDifficulty: defaults.difficulty,
      voicesVolume: defaults.voices,
      startWhen: defaults.manualStart ? "StartPressed" : "AllHeard",
      askNewMic: defaults.askNewMic,
      canAdd: input.canAddPlayer,
    };
  };
  const [checking, checkMic] = createSignal<number>();
  const [naming, askName] = createSignal<number>();
  async function assignMicrophone(id: number, binding: Parameters<MicrophonesHost["setMic"]>[1]) {
    const previous = microphones().mics.find((m) => m.id === id)?.mic;
    await inputHost.setMic(id, binding);
    if (!binding || previous?.deviceId === binding.deviceId || !get().defaults.askNewMic) return;
    askName(id);
  }

  function nameField(id: number) {
    let field!: HTMLInputElement;
    const close = () => askName(undefined);
    async function submit(event: SubmitEvent) {
      event.preventDefault();
      if (!field.value.trim()) return;
      const check = (event.submitter as HTMLButtonElement | null)?.value === "check";
      await mic(id, "room_mic_name", field.value.trim());
      if (check && !microphones().inSong) checkMic(id);
      close();
    }
    return (
      <Dialog class="ukc-dialog name-mic" title={page.t("sofa.room_mic_name")} close={close}>
        <form class="body" onSubmit={(event) => void attempt(submit(event))}>
          <input
            ref={(el) => {
              field = el;
              queueMicrotask(() => {
                el.focus();
                el.select();
              });
            }}
            class="uks-input"
            maxlength="24"
            aria-label={page.t("mics.name")}
            value={get().players.find((p) => p.id === id)?.name ?? ""}
          />
          <button type="submit" class="button go">
            {page.t("sofa.save")}
          </button>
          <button type="submit" class="button" value="check" disabled={microphones().inSong}>
            {page.t("mic.save_check")}
          </button>
        </form>
      </Dialog>
    );
  }

  const added = hostOf<Pick<MicrophonesHost, "addMic" | "calibrateAll"> & { removeMic(id: number): Promise<void> }>({ addMic: c.addPlayer, removeMic: c.removePlayer, calibrateAll: c.calibrateAll });
  const micHost: MicrophonesHost = {
    ...inputHost,
    check: {
      get label() { return t("sofa.check_start"); },
      get player() { return checking(); },
      start: id => checkMic(id),
      mount(root) {
        const close = () => checkMic(undefined);
        const dispose = globalThis.mountMicCheck(root, checking()!, async data =>
          JSON.parse(await c.micCheck(JSON.stringify(data))), t, close);
        return () => { dispose(); close(); };
      },
    },
    setMic: assignMicrophone,
    stopTests: async () => {
      if (audio()) await inputHost.stopTests();
    },
    setMicName: (id, v) => mic(id, "room_mic_name", v),
    setColor: (id, v) => mic(id, "room_color", v),
    setMark: (id, v) => mic(id, "room_mark", v),
    setHeard: (id) => edit("microphones", "heard", id ?? 0),
    setMicDelay: (id, v) => mic(id, "room_delay", v),
    setOffTonight: (id, v) => mic(id, "room_mics_off_tonight", v),
    addMic: added.addMic,
    // The first four stay, only emptied; one that was added goes itself.
    forget: (id) => (id > 4 ? added.removeMic(id) : mic(id, "room_mics_forget", null)),
    setDefaultDifficulty: (v) => edit("microphones", "room_default", v),
    setVoicesVolume: (v) => setVolume("voices", v),
    setStartWhen: (v) => edit("microphones", "manual", v === "StartPressed"),
    setAskNewMic: (on) => edit("microphones", "ask", on),
    copyLoudness: (id) => edit("microphones", "copy", id),
    calibrateAll: added.calibrateAll,
  };
  const output = (): SoundView => {
    const current = audio();
    if (!current)
      return {
        revision: 0,
        options: [],
        output: { key: "", name: "", gain: 0, playingKey: "", note: noSound() ?? null },
        channels: null,
        latencyMs: 0,
        syncTestRuns: false,
        syncTestBlocked: noSound() ?? "",
        holdPicture: false,
        volumes: { master: 0, music: 0, vocals: 0, voices: 0, between: 0 },
        micDelays: { calibrated: 0, estimated: 0 },
      };
    const { output, input, revision } = current;
    const { defaults: d, between } = get();
    const chosen = input.players.filter((p) => p.mic);
    const calibrated = chosen.filter((p) => p.calibrated).length;
    const device = (key: string) => key.slice(0, key.lastIndexOf("|"));
    const options = output.options.filter((o) => device(o.key) === device(output.game.key));
    return {
      ...output,
      revision,
      output: output.game,
      channels: options.length > 1 ? { options, key: output.game.key } : null,
      holdPicture: d.holdPicture,
      volumes: { master: output.game.gain, music: d.music, vocals: d.vocals, voices: d.voices, between: between ? d.between : 0 },
      micDelays: { calibrated, estimated: chosen.length - calibrated },
    };
  };
  const choose = (key: string) => edit("sound", "room_sound_output", key);
  const soundHost: SoundHost = {
    ...outputHost,
    chooseOutput: choose,
    chooseChannels: choose,
    setVolume,
    setHoldPicture: (on) => edit("sound", "room_hold", on),
  };
  const game = hostOf<GameHost>({
    setHideNotes: (v) => edit("game", "hide_notes", v),
    setHidePoints: (v) => edit("game", "hide_points", v),
    setSpeedRound: (v) => edit("game", "speed_round", v),
    setLyricsHiding: (v) => edit("game", "hide_words", HIDING.indexOf(v)),
    changeSettings,
    setNewSongsFor: c.setNewSongsFor,
  });
  return (
    <Show when={!!state()} fallback={<p class="foot-text">{noSound()}</p>}>
      <Show when={naming()} keyed>
        {nameField}
      </Show>
      <SettingsPlace
        shown={target("settings").page ?? "microphones"}
        show={openSettings}
        page={page}
        {...other}
        microphones={{
          host: micHost,
          get view() {
            return microphones();
          },
        }}
        sound={{
          host: soundHost,
          get view() {
            return output();
          },
        }}
        game={{
          host: game,
          get view() {
            const s = get();
            return {
              lyricsHiding: HIDING[s.hiding]!,
              hideNotes: s.notes,
              hidePoints: s.points,
              speedRound: s.speed,
              gridLines: settings().gridLines,
              players: s.players,
              newSongsFor: party().newSongsFor,
            };
          },
        }}
      />
    </Show>
  );
}
