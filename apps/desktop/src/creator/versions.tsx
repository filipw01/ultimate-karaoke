/** Earlier versions of a library song's chart, which the engine kept when it wrote the file. In the song's details. */
import type { LibraryOriginal } from "@uk/engine-client";
import { For, Show, createEffect, createSignal } from "solid-js";
import { say, tip } from "../app-state";
import type { SongRow } from "../bindings";
import { fill } from "../format";
import { language, t } from "../texts";
import { ask, client } from "./engine";
import { placeOf } from "./state";

/** The engine counts in seconds. */
const moment = (atSec: number) => fill("{0:d MMM yyyy, HH:mm}", [atSec * 1000], language());

/** Nothing for a song the engine never wrote. The editor is never open here: the details belong to the table. */
export function KeptVersions(props: { song: SongRow; restored: () => void }) {
  const [versions, setVersions] = createSignal<readonly LibraryOriginal[]>([]);
  const [busy, setBusy] = createSignal(false);
  createEffect(
    () => (client() ? placeOf(props.song) : undefined),
    (place) => {
      let wanted = true;
      setVersions([]);
      if (place) void ask((engine) => engine.listLibraryOriginals(place.folder, place.chart)).then((answer) => wanted && answer && setVersions(answer.originals));
      return () => void (wanted = false);
    },
  );
  const restore = async (version: LibraryOriginal) => {
    const place = placeOf(props.song);
    if (!place) return;
    setBusy(true);
    const answer = await ask((engine) => engine.restoreLibraryOriginal(place.folder, place.chart, version.copy));
    setBusy(false);
    if (!answer) return;
    setVersions(answer.originals);
    say("Success", () => t("creator.version_restored"), moment(version.time));
    props.restored();
  };
  return (
    <Show when={versions().length}>
      <section class="card versions">
        <span class="label">{t("creator.versions")}</span>
        <For each={versions()}>
          {(version, index) => (
            <div class="setting">
              <div>
                {moment(version.time)}
                <Show when={version.current || index() === versions().length - 1}>
                  <p class="muted small">{t(version.current ? "creator.version_now" : "creator.version_first")}</p>
                </Show>
              </div>
              <Show when={!version.current}>
                <button type="button" class="button" disabled={busy()} title={tip(t("creator.version_tip"))} onClick={() => void restore(version)}>
                  {t("creator.version_restore")}
                </button>
              </Show>
            </div>
          )}
        </For>
      </section>
    </Show>
  );
}
