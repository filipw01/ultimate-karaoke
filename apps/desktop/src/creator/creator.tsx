import { Show, createEffect, createMemo, onSettled } from "solid-js";
import { attempt, view, workshop } from "../app-state";
import { commands, tauriEvents } from "../bindings";
import { AddSongs } from "./add";
import { EditorPage, startQuitting } from "./editor";
import { engine, ensureEngine } from "./engine";
import { DownloadOffer, wanted } from "./fetching";
import { ImportProjects, importOpen } from "./import-projects";
import { CreatorWindows } from "./panels";
import { Setup, lookAtSetup } from "./setup";
import { addOpen, editing, lookAtQueue, openAdd, setupOpen } from "./state";

/** What is open over the window in Creator mode, and what goes on without being seen. */
export function Creator() {
  // Entering the Creator starts the engine; whenever it is there, its queue and its parts are looked at
  createEffect(workshop, (now) => void (now && ensureEngine()));
  // The app stops an engine nobody needs, but not while the Creator is open or something is downloaded
  createEffect(() => workshop() || wanted().length > 0, (inUse) => void attempt(commands.setEngineInUse(inUse)));
  const ready = createMemo(() => engine()?.state === "Ready" || engine()?.state === "Busy");
  createEffect(() => [ready(), workshop()] as const, ([ready, mode]) => {
    if (!ready) return;
    void lookAtQueue();
    void lookAtSetup(mode);
  });
  onSettled(() => {
    const drop = tauriEvents.dragDrop.listen(({ payload }) => {
      // The open dialog takes them itself
      if (!workshop() || document.querySelector("dialog[open]")) return;
      void attempt(commands.findAudio(payload.paths)).then((files) => files?.length && openAdd(files.map((file) => ({ kind: "file" as const, ...file }))));
    });
    const quit = startQuitting();
    return () => void [drop, quit].forEach((listening) => listening.then((stop) => stop()));
  });
  return (
    <>
      <Show when={addOpen()}><AddSongs /></Show>
      <Show when={importOpen()}><ImportProjects /></Show>
      <CreatorWindows />
      <DownloadOffer />
    </>
  );
}

/** In the table's place: the first use, or the song that is open. */
export const coversTable = () => workshop() && (setupOpen() || editing() !== undefined);

/** A song is open for editing and seen: it has the whole window, and only closing it leads back. */
export const editorFills = () => view() === "workshop" && editing() !== undefined && coversTable() && !setupOpen();

export function CreatorPage() {
  return (
    <Show when={setupOpen()} fallback={<Show when={editing()}>{(open) => <EditorPage song={open().song} session={open().session} />}</Show>}>
      <Setup />
    </Show>
  );
}
