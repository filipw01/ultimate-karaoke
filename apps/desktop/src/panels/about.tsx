import { For, Show, createSignal, onSettled } from "solid-js";
import { appName, attempt, info, setAboutOpen } from "../app-state";
import { commands } from "../bindings";
import { language, t } from "../texts";
import { Updates, replacingApp } from "./updates";
import { Dialog } from "../ui/dialog";

/** The version and what it brought. */
export function About() {
  const [notes, setNotes] = createSignal<readonly string[]>([]);
  onSettled(() => void attempt(commands.whatsNew(language())).then((notes) => notes && setNotes(notes)));
  return (
    <Dialog class="ukc-dialog about" title={t("about.title")} close={() => { if (!replacingApp()) setAboutOpen(false); }}>
      <div class="body">
        <strong>{appName()}</strong>
        <p class="muted">{t("about.version", info()?.version ?? "")}</p>
        <Updates />
        <Show when={notes().length}>
          <span class="label">{t("update.whats_new")}</span>
          <ul>
            <For each={notes()}>{(note) => <li>{note}</li>}</For>
          </ul>
        </Show>
      </div>
    </Dialog>
  );
}
