import { For, Show, createEffect, createMemo, onSettled } from "solid-js";
import { attempt, mode } from "../app-state";
import { commands, tauriEvents } from "../bindings";
import { chosenIds, result, songById } from "../library/state";
import { number, type TextKey, t } from "../texts";
import { Icon } from "../ui/icon";
import { AddSongs, canRegenerate } from "./add";
import { EditorPage, startQuitting } from "./editor";
import { engine, ensureEngine } from "./engine";
import { DownloadOffer, wanted } from "./fetching";
import { FixAndRetry } from "./fix";
import type { Shown } from "./jobs";
import { ImportProjects, importOpen } from "./old-projects";
import { browse } from "./panel";
import { CreatorWindows } from "./panels";
import { Setup, lookAtSetup } from "./setup";
import { addOpen, chosenJobs, counts, editing, fixing, lookAtQueue, openAdd, setFixing, setShown, setupOpen, shown } from "./state";

const CHIPS: { shown: Shown; label: TextKey }[] = [
  { shown: "all", label: "creator.all" },
  { shown: "drafts", label: "library.filter_drafts" },
  { shown: "queue", label: "creator.in_queue" },
  { shown: "attention", label: "creator.needs_attention" },
  { shown: "look", label: "creator.needs_a_look" },
];

/** What is open over the window in Creator mode, and what goes on without being seen. */
export function Creator() {
  // Entering the Creator starts the engine; whenever it is there, its queue and its parts are looked at
  createEffect(mode, (now) => void (now === "creator" && ensureEngine()));
  // The app stops an engine nobody needs, but not while the Creator is open or something is downloaded
  createEffect(() => mode() === "creator" || wanted().length > 0, (inUse) => void attempt(commands.setEngineInUse(inUse)));
  const ready = createMemo(() => engine()?.state === "Ready" || engine()?.state === "Busy");
  createEffect(() => [ready(), mode()] as const, ([ready, mode]) => {
    if (!ready) return;
    void lookAtQueue();
    void lookAtSetup(mode === "creator");
  });
  onSettled(() => {
    const drop = tauriEvents.dragDrop.listen(({ payload }) => {
      // The open dialog takes them itself
      if (mode() !== "creator" || document.querySelector("dialog[open]")) return;
      void attempt(commands.findAudio(payload.paths)).then((files) => files?.length && openAdd(files.map((file) => ({ kind: "file" as const, ...file }))));
    });
    const quit = startQuitting();
    return () => void [drop, quit].forEach((listening) => listening.then((stop) => stop()));
  });
  return (
    <>
      <Show when={addOpen()}><AddSongs /></Show>
      <Show when={fixing()}>{(sessions) => <FixAndRetry sessions={sessions()} />}</Show>
      <Show when={importOpen()}><ImportProjects /></Show>
      <CreatorWindows />
      <DownloadOffer />
    </>
  );
}

/** Above the table: what is shown, and what is done with the chosen songs. */
export function CreatorBar() {
  const count = (of: Shown) => (of === "drafts" ? (result()?.drafts ?? 0) : of === "all" ? undefined : counts()[of]);
  const chips = createMemo(() => CHIPS.filter((chip) => chip.shown !== "look" || shown() === "look" || counts().look > 0));
  const failed = createMemo(() => chosenJobs().filter((job) => job.state === "attention"));
  const again = createMemo(() => chosenIds().map(songById).filter((song) => canRegenerate(song)));
  return (
    <div class="creator-bar">
      <button type="button" class="button" data-do="workshop" onClick={()=>browse(false)}>
        <Icon name="back" class="md" />{t("tv.row_workshop")}
      </button>
      <button type="button" class="button go" data-do="add" onClick={() => openAdd([])}>
        <Icon name="add" class="md" />
        {t("add.title")}
      </button>
      <div class="segments">
        <For each={chips()} keyed={(chip) => chip.shown}>
          {(chip) => (
            <button type="button" data-shown={chip().shown} aria-pressed={shown() === chip().shown ? "true" : "false"} onClick={() => setShown(chip().shown)}>
              {t(chip().label)}
              {count(chip().shown) === undefined ? "" : ` (${number(count(chip().shown)!)})`}
            </button>
          )}
        </For>
      </div>
      <span class="space" />
      <Show when={failed().length}>
        <button type="button" class="button" data-do="fix" onClick={() => setFixing(failed().map((job) => job.item.id))}>
          <Icon name="build" class="md" />
          {t("fix.title_n", failed().length)}
        </button>
      </Show>
      <Show when={again().length > 1}>
        <button type="button" class="button" onClick={() => openAdd(again().map((song) => ({ kind: "song" as const, song: song! })))}>
          <Icon name="refresh" class="md" />
          {t("creator.again_n", again().length)}
        </button>
      </Show>
    </div>
  );
}

/** In the table's place: the first use, or the song that is open. */
export const coversTable = () => mode() === "creator" && (setupOpen() || editing() !== undefined);

export function CreatorPage() {
  return (
    <Show when={setupOpen()} fallback={<Show when={editing()}>{(open) => <EditorPage song={open().song} session={open().session} />}</Show>}>
      <Setup />
    </Show>
  );
}
