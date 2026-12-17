import type { EngineDownload, SongChoices } from "@uk/engine-client";
import { For, Show, createEffect, createMemo, createSignal } from "solid-js";
import { t } from "../texts";
import { client } from "./engine";
import { type StepValues, isUsed } from "./jobs";
import { size } from "./setup";

/** What the engine has to download before these songs can be made. `found`: queueing them is a yes to these. */
export function Downloads(props: {
  languages: readonly (readonly [string, string])[];
  settings: StepValues;
  link: boolean;
  found: (parts: readonly EngineDownload[]) => void;
}) {
  const [missing, setMissing] = createSignal<readonly EngineDownload[]>([]);
  const questions = createMemo(() => {
    const { separate, lyrics, align } = props.settings;
    const choices = new Set(props.languages.map(([language, language2]) =>
      JSON.stringify({
        language, language2, separate: separate?.engine, lyrics: lyrics?.source, model: lyrics?.model, align: align?.engine, youtube: props.link,
        // As a word: the client leaves out what is false
        ...(lyrics?.word_times === false && { word_times: "false" }),
      })));
    return [...choices].join("\n");
  });
  createEffect(questions, (asked) => {
    let wanted = true;
    const timer = setTimeout(() => void look(asked).then((found) => wanted && setMissing(found), () => wanted && setMissing([])), 150);
    return () => {
      wanted = false;
      clearTimeout(timer);
    };
  });
  const used = createMemo(() => missing().filter((part) => isUsed(part, props.settings, props.languages.flat())));
  createEffect(used, (parts) => props.found(parts));
  return (
    <Show when={used().length}>
      <div class="downloads">
        <span class="label">{t("set.downloads")}</span>
        <Parts parts={used()} />
      </div>
    </Show>
  );
}

/** Each with its size and its licence. */
export function Parts(props: { parts: readonly EngineDownload[] }) {
  return (
    <ul class="parts-to-get">
      <For each={props.parts} keyed={(part) => part.id}>
        {(part) => (
          <li class="small" data-download={part().id}>
            {part().name} <span class="muted">· {sizeOf([part()])} · {t("setup.licence", part().licence)}</span>
            <Show when={part().non_commercial}> <span class="chip wide-chip">{t("setup.non_commercial")}</span></Show>
          </li>
        )}
      </For>
    </ul>
  );
}

export const sizeOf = (parts: readonly EngineDownload[]) => size(parts.reduce((sum, part) => sum + part.bytes, 0) / 1e6);

/** Each once, whatever number of songs needs it. */
async function look(questions: string): Promise<EngineDownload[]> {
  const engine = client();
  if (!engine || !questions) return [];
  const answers = await Promise.all(questions.split("\n").map((choices) => engine.getDownloads(JSON.parse(choices) as SongChoices)));
  const all = answers.flatMap((answer) => answer.downloads).filter((part) => !part.installed);
  return [...new Map(all.map((part) => [part.id, part])).values()];
}
