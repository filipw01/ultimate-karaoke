/** Projects from another data folder of the engine, such as another computer's: it is only read, and they are copied one by one. */

import { createRequest } from "@uk/engine-client";
import { For, Show, createEffect, createMemo, createSignal, flush, onSettled } from "solid-js";
import { attempt } from "../app-state";
import { commands } from "../bindings";
import { t } from "../texts";
import { Dropdown } from "../ui/controls";
import { Dialog } from "../ui/dialog";
import { FolderButton } from "./folder-button";
import { size } from "./setup";
import { ask, engine } from "./engine";
import { folders, lookAtQueue, saveFolder } from "./state";
import { type ImportProject, type Skipped, isChosenFirst, isNotInLibrary, kindOf, needsFolder } from "./import-projects-list";

const [importOpen, setImportOpen] = createSignal(false);
export { importOpen, setImportOpen };

let look: ((folder: string) => Promise<void>) | undefined;
/** For the self-check: as if the folder was chosen. */
export const lookAtFolder = (folder: string) => look?.(folder);

type Plan = { import: { id: string }[]; skipped: Skipped[]; bytes: number; free_bytes: number; enough_space: boolean };

/** The client does not have these calls: there is one screen for them. */
const post = <T,>(path: string, body: object) =>
  ask(() => createRequest(`http://127.0.0.1:${engine()?.port}/api`, null)<T>("POST", path, { body }));

export function ImportProjects() {
  const [folder, setFolder] = createSignal("");
  const [projects, setProjects] = createSignal<readonly ImportProject[] | undefined>(undefined);
  const [chosen, setChosen] = createSignal<ReadonlySet<string>>(new Set());
  const [chosenPlace, setSaveIn] = createSignal<string | undefined>(undefined);
  const saveIn = () => chosenPlace() ?? folders()[0]?.path ?? "";
  const [plan, setPlan] = createSignal<Plan | undefined>(undefined);
  const [at, setAt] = createSignal<number | undefined>(undefined);
  const [failed, setFailed] = createSignal<ReadonlyMap<string, string>>(new Map());
  const [copied, setCopied] = createSignal<ReadonlySet<string>>(new Set());
  let stopped = false;

  look = async (path) => {
    setFolder(path);
    setProjects(undefined);
    const found = await post<{ folder: string; sessions: ImportProject[] }>("/session-import/list", { folder: path });
    if (!found) return;
    setFolder(found.folder);
    setProjects(found.sessions);
    setChosen(new Set(found.sessions.filter(isChosenFirst).map((project) => project.id)));
  };
  const choose = async () => {
    const path = await attempt(commands.chooseFolder(t("import.choose")));
    if (path) await look?.(path);
  };
  onSettled(() => () => void (stopped = true));

  const isHere = (project: ImportProject) => project.already_here || copied().has(project.id);
  const todo = createMemo(() => projects()?.filter((project) => chosen().has(project.id) && !isHere(project)) ?? []);
  const toggle = (id: string) => setChosen((all) => new Set(all.has(id) ? [...all].filter((other) => other !== id) : [...all, id]));

  // What it would do, and whether the disk has room for it
  createEffect(() => [folder(), todo().map((project) => project.id), at()] as const, ([path, ids, at]) => {
    if (!path || !ids.length || at !== undefined) return void (ids.length || setPlan(undefined));
    let wanted = true;
    const timer = setTimeout(() => void post<Plan>("/session-import", { folder: path, ids }).then((next) => wanted && setPlan(next)), 200);
    return () => {
      wanted = false;
      clearTimeout(timer);
    };
  });

  const copyAll = async () => {
    const orders = todo();
    if (orders.some(needsFolder) && !(await saveFolder(saveIn()))) return;
    setFailed(new Map());
    for (const [i, project] of orders.entries()) {
      if (stopped) break;
      setAt(i);
      flush();
      const { id } = project;
      const answer = await post<Plan>("/session-import", { folder: folder(), ids: [id], dry_run: false });
      const refused = answer?.skipped[0];
      if (!answer) break;
      if (refused) {
        setFailed((all) => new Map(all).set(id, refused.error ?? t(`import.skipped_${refused.reason}`)));
        continue;
      }
      setCopied((all) => new Set(all).add(id));
      flush();
      // A project is seen here as a song of the library or of the queue
      if (kindOf(project) === "unfinished") await ask((engine) => engine.retryQueuedSong(id, {}));
      else if (isNotInLibrary(project)) await ask((engine) => engine.syncSongOutput(id));
      void lookAtQueue();
    }
    setAt(undefined);
    flush();
  };

  const close = () => setImportOpen(false);
  return (
    <Dialog class="ukc-dialog import" keep={at() !== undefined} title={t("import.title")} close={close}>
      <div class="ukc-body">
        <p class="small">{t("import.about")}</p>
        <div class="setting">
          <span class="ellipsis small muted" title={folder()}><bdi>{folder() || t("import.no_folder")}</bdi></span>
          <button type="button" class="button" disabled={at() !== undefined} onClick={() => void choose()}>{t("import.choose")}</button>
        </div>
        <Show when={projects()}>
          {(found) => (
            <Show when={found().length} fallback={<p class="muted">{t("import.none")}</p>}>
              <ul class="projects">
                <For each={found()} keyed={(project) => project.id}>
                  {(project) => (
                    <li data-project={project().id}>
                      <label>
                        <input
                          type="checkbox"
                          checked={chosen().has(project().id) || isHere(project())}
                          disabled={isHere(project()) || project().state === "unreadable" || at() !== undefined}
                          onChange={() => toggle(project().id)}
                        />
                        <span class="two-lines">
                          <span class="ellipsis">{nameOf(project())}</span>
                          <span class={["small ellipsis", failed().has(project().id) ? "bad" : "muted"]}>
                            {failed().get(project().id) ?? aboutOf(project(), isHere(project()))}
                          </span>
                        </span>
                        <span class="small muted">{size(project().bytes / 1e6)}</span>
                      </label>
                    </li>
                  )}
                </For>
              </ul>
            </Show>
          )}
        </Show>
        <Show when={todo().some(needsFolder)}>
          <div class="setting">
            <span>{t("import.save_in")}</span>
            <Show when={folders().length} fallback={<FolderButton />}>
              <Dropdown width="280px" options={folders().map((f) => ({ value: f.path!, label: f.label }))} value={saveIn()} tip={saveIn()} change={setSaveIn} />
            </Show>
          </div>
        </Show>
        <Show when={todo().length ? plan() : undefined}>
          {(now) => (
            <p class={["small", now().enough_space ? "muted" : "bad"]} data-room="">
              {t(now().enough_space ? "import.room" : "import.no_room", size(now().bytes / 1e6), size(now().free_bytes / 1e6))}
            </p>
          )}
        </Show>
        <p class="small">{t("import.one_app")}</p>
      </div>
      <div class="ukc-foot">
        <Show when={at() !== undefined}>
          <span class="small">{t("import.copying", at()! + 1, at()! + todo().length)}</span>
        </Show>
        <button type="button" class="button" onClick={close}>{t(at() === undefined ? "window.close" : "import.stop")}</button>
        <button
          type="button"
          class="button go"
          data-do="import"
          disabled={!todo().length || at() !== undefined || plan()?.enough_space === false || (todo().some(needsFolder) && !saveIn())}
          onClick={() => void copyAll()}
        >
          {t("import.copy_n", todo().length)}
        </button>
      </div>
    </Dialog>
  );
}

const nameOf = ({ artist, title, id }: ImportProject) => [artist, title].filter(Boolean).join(" – ") || id;

function aboutOf(project: ImportProject, here: boolean): string {
  if (here) return t("import.here");
  return [
    t(`import.kind_${kindOf(project)}`),
    project.missing.length > 0 && t("import.missing"),
    project.song_folder_exists === false && t("import.folder_gone"),
  ].filter(Boolean).join(" · ");
}
