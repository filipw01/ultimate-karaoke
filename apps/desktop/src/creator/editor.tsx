import { type EditorEngine, type EditorHandle, Editor } from "@uk/editor";
import { type EngineClient, EngineError } from "@uk/engine-client";
import { Show, createEffect, createMemo } from "solid-js";
import { type Targets, type View, info, say, setView } from "../app-state";
import { type SongRow, commands, events } from "../bindings";
import { videoPreview } from "../game/video-preview";
import { videoOf } from "../library/picture";
import { result } from "../library/state";
import { noSound } from "../sound/audio";
import { language, t } from "../texts";
import { Icon } from "../ui/icon";
import { client, reasonFor } from "./engine";
import { editorSound } from "./editor-sound";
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
    return await question(engine);
  } catch (error) {
    // What the engine said stays as it is: the editor reads from it which download is missing
    throw error instanceof EngineError ? error : new Error(reasonFor(error));
  }
}

type Call = (...args: unknown[]) => unknown;

/**
 * The client, looked up for every call: the engine may have been started anew, on another port. Addresses come at once,
 * and so does the function that stops a download. The editor itself asks before one and tells what went wrong.
 */
const engine = new Proxy({} as EditorEngine, {
  get: (_, name: keyof EditorEngine) => (...args: unknown[]) => {
    const call = (engine: EngineClient) => (engine[name] as Call)(...args);
    if (name.endsWith("Url")) return client() ? call(client()!) : "";
    if (name === "streamDownload" && client()) return call(client()!);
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
  processAgain: async () => {
    const { song } = editing()!;
    const job = jobOfSong(song.id);
    if (job) {
      if (open && !(await open.save())) return;
      closeSong();
      setFixing([job.item.id]);
    }
    else openAdd([{ kind: "song", song }]);
  },
  knownTags: async () => result()?.filters.tags.map((tag) => tag.value) ?? [],
  videoPreview,
  // The song's folder has the one the TV shows. The engine has its copy of a song opened from elsewhere, and answers 404 without one
  songVideo: () => {
    const { song, session } = editing() ?? {};
    const engine = client();
    return [...(song ? [videoOf(song.id)] : []), ...(engine && session ? [engine.getDownloadVideoUrl(session)] : [])];
  },
  settings: {
    read: (key: string) => commands.editorSetting(key),
    write: async (key: string, value: string) => void (await commands.saveEditorSetting(key, value)),
  },
};

/** The song that is open, in the table's place. */
export function EditorPage(props: { song: SongRow; session: string | undefined }) {
  const sound = editorSound();
  // The engine has made the open song again
  createEffect(
    () => jobs().find((job) => job.item.id === props.session)?.state,
    (state, before) => void (state === "done" && before && before !== "done" && open?.reload()),
  );
  // It may have been stopped while somebody sang. Once the song is open, it stays open whatever the engine does
  const ready = createMemo<boolean>((before) => before || client() !== undefined);
  return (
    <div class="creator editor">
      <Show when={noSound()}>
        <p class="no-sound muted small">
          <Icon name="noSound" class="sm" />
          {noSound()}
        </p>
      </Show>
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
        {(session) => <Editor session={session()} engine={engine} audio={sound} host={host} t={t} language={language()} handle={setOpen} />}
      </Show>
    </div>
  );
}

/**
 * Out of the Workshop. To Songs the table changes its mode, which closes the editor, so the song is saved first, and stays
 * open in the Workshop. The TV and the settings lie over it: the editor stays as it is.
 */
export async function leaveWorkshop<P extends View>(to: P, target?: Targets[P]) {
  if (to !== "songs" || !open || (await open.save())) setView(to, target);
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
    say("Warning", () => t("creator.folder_failed"), reasonFor(error));
    return false;
  }
}

/** Saves the open song, then quits. What cannot be saved is told, and closing the window again quits anyway. */
export async function quit() {
  const session = editing()?.session;
  if (!open || ((await open.save()) && (!session || (await writtenInItsFolder(session))))) return void (await commands.quit());
  say("Warning", () => t("creator.quit_unsaved"));
  setTimeout(() => open && void commands.setUnsavedWork(true), 15_000);
}

export const startQuitting = () => events.quitAsked.listen(() => void quit());
