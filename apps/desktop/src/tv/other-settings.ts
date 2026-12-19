import { listen } from "@tauri-apps/api/event";
import { createSignal, onSettled, createEffect } from "solid-js";
import type {
  MakingSettings,
  MakingHost,
  OnlineHost,
  LogHost,
  SongsHost as FolderHost,
} from "../../../../packages/sofa/src/settings-host";
import { GROUPS } from "../../../../packages/sofa/src/shortcuts";
import { attempt, changeSettings, chooseLanguage, hostOf, info, settings, setView, say } from "../app-state";
import { commands as c, events, type YtDlpState } from "../bindings";
import { client, engine, ensureEngine } from "../creator/engine";
import { languageOptions } from "../creator/languages";
import { quit } from "../creator/editor";
import { setImportOpen } from "../creator/old-projects";
import { setStorageOpen } from "../creator/panels";
import { lookAtSetup } from "../creator/setup";
import { pause, queue, rememberLanguage, saveFolder, setSetupOpen, startLanguage } from "../creator/state";
import { scanning, sources } from "../library/state";
import { usdb } from "../party/state";
import { isCodeFullScreen, songbook, songbookHost } from "../sound/songbook";
import { language, t } from "../texts";

async function ready() {
  const api = await ensureEngine();
  if (!api) throw new Error(t("creator.engine_gone"));
  return api;
}

export function otherSettings() {
  const [crashes, count] = createSignal(0);
  const [restart, wait] = createSignal(false);
  const [yt, show] = createSignal<YtDlpState>();
  const [account, login] = createSignal<string | null>(null);
  const [mics, devices] = createSignal<{ value: string; label: string }[]>([]);
  const [format, update] = createSignal({ folder: "", videoHeight: 1080, audioFormat: "mp3" as "mp3" | "ogg" });
  const [editor, setEditor] = createSignal({
    auto: true,
    everyMin: 10,
    micId: null as string | null,
    micGain: 1,
    tolerance: 3,
    pitchLine: false,
    hidden: [] as readonly string[],
  });
  async function loadEditor() {
    const [backups, voices, tools] = await Promise.all(
      ["backups", "voices", "tools.hidden"].map((k) => c.editorSetting("editor." + k)),
    );
    setEditor((old) => ({
      ...old,
      ...JSON.parse(backups || "{}"),
      ...JSON.parse(voices || "{}"),
      hidden: JSON.parse(tools || "[]"),
    }));
    devices((await c.editorMicrophones()).map((m) => ({ value: m.id, label: m.name })));
  }
  onSettled(() => {
    void attempt(loadEditor());
    void attempt(c.countCrashReports().then(count));
    void attempt(c.ytDlp().then(show));
    const off = events.ytDlpChanged.listen(({ payload }) => void show(payload));
    const room = listen<string>("room-changed", ({ payload }) => {
      if (payload === "room_backups") void attempt(loadEditor());
    });
    return () => {
      void off.then((stop) => stop());
      void room.then((stop) => stop());
    };
  });
  const refresh = async () => {
    const api = client();
    if (!api) return;
    const song = await api.getSongSettings();
    update({ folder: song.folder, videoHeight: song.video_height, audioFormat: song.audio_format });
    login((await api.getUsdbAccount()).username || null);
  };
  createEffect(
    () => engine()?.state,
    (state) => {
      if (state === "Ready") void attempt(refresh());
    },
  );
  const changeMaking = async (change: Partial<MakingSettings>) => {
    if (change.language) await rememberLanguage(change.language);
    if (change.videoHeight || change.audioFormat) {
      const api = await ready();
      const old = await api.getSongSettings();
      await api.saveSongSettings({
        ...old,
        video_height: change.videoHeight ?? old.video_height,
        audio_format: change.audioFormat ?? old.audio_format,
      });
      await refresh();
    }
    const { auto, everyMin, micId, micGain, tolerance, pitchLine, hidden } = { ...editor(), ...change };
    const save = (k: string, v: unknown) => c.saveEditorSetting("editor." + k, JSON.stringify(v));
    if ("auto" in change || "everyMin" in change) await save("backups", { auto, everyMin });
    if ("hidden" in change) await save("tools.hidden", hidden);
    if (["micId", "micGain", "tolerance", "pitchLine"].some((k) => k in change))
      await save("voices", { micId, micGain, tolerance, pitchLine });
    setEditor({ auto, everyMin, micId, micGain, tolerance, pitchLine, hidden });
  };
  const making = hostOf<MakingHost>({
    changeSettings: changeMaking,
    async chooseFolder() {
      const folder = await c.chooseFolder(t("sources.add_folder_title"));
      if (folder && (await saveFolder(folder))) await refresh();
    },
    setRunning: async (on) => {
      if (on) await ready();
      else await c.stopEngine();
    },
    setPaused: pause,
    async openModelDownloads() {
      setView("workshop");
      await lookAtSetup(false);
      setSetupOpen(true);
    },
    async openStorage() {
      setStorageOpen(true);
    },
  });
  const online = hostOf<OnlineHost>({
    async login(which, user, password) {
      if (which === "app") {
        if (!(await c.connectUsdb(user, password))) throw new Error(usdb()?.status || t("sofa.room_failed"));
      } else login((await (await ready()).setUsdbAccount(user, password)).username || null);
    },
    async logout(which) {
      if (which === "app") await c.disconnectUsdb();
      else {
        await (await ready()).setUsdbAccount("", "");
        await refresh();
      }
    },
    async useAppLogin() {
      await ready();
      await c.giveEngineUsdbLogin();
      await refresh();
    },
    setEnabled: c.setUsdbEnabled,
    syncUsdb: c.syncUsdb,
    stopSync: c.stopUsdbSync,
    setTextsMode: c.setTextsMode,
    setPaused: c.pauseTexts,
    chooseTextsFolder: () => c.chooseTextsFolder(t("sources.texts_folder_title")),
    resetTextsFolder: c.resetTextsFolder,
    showTextsFolder: c.openTextsFolder,
    updateYtDlp: c.updateYtDlp,
  });
  const log = hostOf<LogHost>({
    openTodaysLog: c.openTodaysLog,
    openLogFolder: c.openLogFolder,
    openDataFolder: c.openDataFolder,
    openCrashReports: c.showNewestCrashReport,
    openEngineLog: c.openEngineLog,
    async backUp() {
      const b = await c.backUp(t("settings.backup_title"));
      if (b) say("Success", () => t("settings.backup_saved", b.documents, b.file));
    },
    async restore() {
      if (await c.restore(t("settings.restore_title"))) wait(true);
    },
    async takeOverUltrastarDj() {
      await c.takeOverUltrastarDj();
      wait(true);
    },
    async importProjects() {
      setImportOpen(true);
    },
    quit,
  });
  const songs = hostOf<FolderHost>({
    changeSettings: (change) =>
      changeSettings({ ...change, ...(change.columns ? { columns: [...change.columns] } : {}) } as Partial<
        ReturnType<typeof settings>
      >),
    addSource: () => c.addSource(t("sources.add_folder_title")),
    setSourceEnabled: c.setSourceEnabled,
    openSourceFolder: c.openSourceFolder,
    removeSource: c.removeSource,
    rescanSource: c.rescanSource,
  });
  return {
    making: {
      host: making,
      get view() {
        return {
          ...editor(),
          ...format(),
          language: startLanguage(),
          languages: languageOptions(language()),
          microphones: mics(),
          running: !!client(),
          paused: queue().paused,
        };
      },
    },
    log: {
      host: log,
      get view() {
        return { crashes: crashes(), restartNeeded: restart(), canTakeOver: !!info()?.has_ultrastar_dj };
      },
    },
    online: {
      host: online,
      get view() {
        const db = usdb();
        return {
          accounts: { app: db?.username ?? null, engine: account() },
          enabled: !!db?.enabled,
          syncing: !!db?.syncing,
          mode: db?.texts.mode ?? ("Loaded" as const),
          paused: !!db?.texts.paused,
          folder: db?.texts.folder ?? null,
          progress: db?.status ?? "",
          version: yt()?.version ?? null,
          updateTo: yt()?.updateAvailable ? (yt()?.latest ?? null) : null,
          updating: !!yt()?.isBusy,
        };
      },
    },
    phones: {
      host: songbookHost,
      get view() {
        return { ...songbook()!, isCodeFullScreen: isCodeFullScreen() };
      },
    },
    video: {
      host: { changeSettings },
      get view() {
        return settings();
      },
    },
    language: {
      host: { chooseLanguage, changeSettings },
      get view() {
        return { language: language() === "pl" ? ("pl" as const) : ("en" as const), tooltips: settings().tooltips };
      },
    },
    songs: {
      host: songs,
      get view() {
        return {
          ...settings(),
          columns: settings().columns.filter((c) => c !== "Title"),
          sources: sources().flatMap((s) => (s.path ? [{ ...s, path: s.path }] : [])),
          scanning: scanning() ?? null,
        };
      },
    },
    shortcuts: { groups: GROUPS },
  };
}
