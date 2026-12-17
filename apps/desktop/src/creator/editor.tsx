import { type EditorAudio, type EditorEngine, type EditorHandle, Editor } from "@uk/editor";
import type { EngineClient, EngineDownload } from "@uk/engine-client";
import { Show, createEffect, createMemo, onSettled } from "solid-js";
import { FakeAudio } from "../../../../packages/editor/demo/fakes.ts";
import { info, say, setMode } from "../app-state";
import { type SongRow, commands, events } from "../bindings";
import { result } from "../library/state";
import { language, t } from "../texts";
import { Icon } from "../ui/icon";
import { client, reasonFor } from "./engine";
import { offer, withOffer } from "./fetching";
import { type Direction, closeSong, editNeighbour, editing, jobOfSong, jobs, neighbour, openAdd, setFixing } from "./state";

/** The open song's editor, once it has loaded. */
let open: EditorHandle | null = null;

function setOpen(handle: EditorHandle | null) {
  open = handle;
  void commands.setUnsavedWork(handle !== null);
}

async function asked<T>(question: (engine: EngineClient) => T | Promise<T>): Promise<T> {
  const engine = client();
  if (!engine) throw new Error(t("creator.engine_gone"));
  try {
    return await withOffer(engine, question);
  } catch (error) {
    throw new Error(reasonFor(error));
  }
}

type Call = (...args: unknown[]) => unknown;

/** A stream that stops for a download says which: the question for it comes over the editor, which tells the rest. */
const heard = (arg: unknown) =>
  typeof arg !== "function" ? arg : (...said: unknown[]) => {
    const parts = (said[0] as { downloads?: readonly EngineDownload[] } | undefined)?.downloads;
    if (parts?.length) void offer(parts);
    return (arg as Call)(...said);
  };

/** The client, looked up for every call: the engine may have been started anew, on another port. Addresses come at once. */
const engine = new Proxy({} as EditorEngine, {
  get: (_, name: keyof EditorEngine) => (...args: unknown[]) => {
    const call = (engine: EngineClient) => (engine[name] as Call)(...args.map(heard));
    if (name.endsWith("Url")) return client() ? call(client()!) : "";
    // A check never asks the real USDB
    if (name.includes("Usdb") && info()?.check) return Promise.reject(new Error("not in a check"));
    return asked(call);
  },
});

const host = {
  close: () => {
    const session = editing()?.session;
    closeSong();
    if (session) void writtenInItsFolder(session);
  },
  openSong: (direction: Direction) => void editNeighbour(direction),
  neighbours: () => ({ previous: neighbour("previous") !== undefined, next: neighbour("next") !== undefined }),
  // A song of the queue has its steps to choose from; another one is made again as from the library
  processAgain: () => {
    const { song } = editing()!;
    const job = jobOfSong(song.id);
    if (job) setFixing([job.item.id]);
    else openAdd([{ kind: "song", song }]);
  },
  knownTags: async () => result()?.filters.tags.map((tag) => tag.value) ?? [],
  settings: {
    read: (key: string) => commands.editorSetting(key),
    write: async (key: string, value: string) => void (await commands.saveEditorSetting(key, value)),
  },
};

/** Nothing is heard until the core plays the song (crates/uk-app). The playhead moves, so the editor can be tried. */
class Silence extends FakeAudio {
  readonly #song: { now: () => number; durationMs: number };

  constructor() {
    const song = { now: () => performance.now(), durationMs: 0 };
    super(song);
    this.#song = song;
  }

  override async open(song: Parameters<EditorAudio["open"]>[0]) {
    this.#song.durationMs = (await engine.getEditorData(song.sessionId)).audio_duration * 1000;
    return super.open(song);
  }

  override tick() {
    super.tick();
    // What it was asked is of interest to the package's tests only
    this.calls.length = 0;
  }
}

/** The song that is open, in the table's place. */
export function EditorPage(props: { song: SongRow; session: string | undefined }) {
  const audio = new Silence();
  onSettled(() => {
    const ticks = setInterval(() => audio.tick(), 50);
    return () => clearInterval(ticks);
  });
  // The engine has made the open song again
  createEffect(
    () => jobs().find((job) => job.item.id === props.session)?.state,
    (state, before) => void (state === "done" && before && before !== "done" && open?.reload()),
  );
  // It may have been stopped while somebody sang. Once the song is open, it stays open whatever the engine does
  const ready = createMemo<boolean>((before) => before || client() !== undefined);
  return (
    <div class="creator editor">
      <p class="no-sound muted small">
        <Icon name="noSound" class="sm" />
        {t("creator.no_sound_yet")}
      </p>
      <Show
        when={ready() && props.session}
        fallback={(
          <div class="opening">
            <span class="title">{props.song.artist} – {props.song.title}</span>
            <p class="muted">{t("creator.opening")}</p>
            <button type="button" class="button" data-do="back" onClick={closeSong}>
              <Icon name="back" class="md" />
              {t("creator.back")}
            </button>
          </div>
        )}
      >
        {(session) => <Editor session={session()} engine={engine} audio={audio} host={host} t={t} language={language()} handle={setOpen} />}
      </Show>
    </div>
  );
}

/** To the DJ's side. The song stays open in the Creator. */
export async function leaveForDj() {
  if (!open || (await open.save())) setMode("dj");
}

const WRITING_MS = 20_000;

/** After saving, the engine writes the chart into the song's folder. False: it could not, which is told. */
async function writtenInItsFolder(session: string): Promise<boolean> {
  const end = performance.now() + WRITING_MS;
  try {
    for (;;) {
      const { saving, error } = await asked((engine) => engine.getSongOutput(session));
      if (error) throw new Error(error);
      if (!saving || performance.now() > end) return !saving;
      await new Promise((next) => setTimeout(next, 100));
    }
  } catch (error) {
    say("Warning", t("creator.folder_failed"), (error as Error).message);
    return false;
  }
}

/** Saves the open song, then quits. What cannot be saved is told, and closing the window again quits anyway. */
export async function quit() {
  const session = editing()?.session;
  if (!open || ((await open.save()) && (!session || (await writtenInItsFolder(session))))) return void (await commands.quit());
  say("Warning", t("creator.quit_unsaved"));
  setTimeout(() => open && void commands.setUnsavedWork(true), 15_000);
}

export const startQuitting = () => events.quitAsked.listen(() => void quit());
