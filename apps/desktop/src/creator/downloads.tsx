import type { EngineDownload, SongChoices } from "@uk/engine-client";
import { type DownloadRow, DownloadRows } from "@uk/editor/download-rows";
import { Show, createEffect, createMemo, createSignal } from "solid-js";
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
        word_times: lyrics?.word_times,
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
        <span class="label">{t("set.downloads")} · {sizeOf(used())}</span>
        <DownloadRows rows={used().map((part) => rowOf(part))} t={t} />
      </div>
    </Show>
  );
}

/** With its size and its licence. */
export const rowOf = (part: EngineDownload, how: Pick<DownloadRow, "state" | "percent" | "error"> = {}): DownloadRow => ({
  id: part.id, name: part.name, size: sizeOf([part]), licence: part.licence, nonCommercial: part.non_commercial, ...how,
});

export const sizeOf = (parts: readonly EngineDownload[]) => size(parts.reduce((sum, part) => sum + part.bytes, 0) / 1e6);

/** Each once, whatever number of songs needs it. */
async function look(questions: string): Promise<EngineDownload[]> {
  const engine = client();
  if (!engine || !questions) return [];
  const answers = await Promise.all(questions.split("\n").map((choices) => engine.getDownloads(JSON.parse(choices) as SongChoices)));
  const all = answers.flatMap((answer) => answer.downloads).filter((part) => !part.installed);
  return [...new Map(all.map((part) => [part.id, part])).values()];
}
