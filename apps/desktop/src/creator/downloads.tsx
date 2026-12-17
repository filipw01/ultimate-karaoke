import type { EngineDownload, SongChoices } from "@uk/engine-client";
import { For, Show, createEffect, createMemo, createSignal } from "solid-js";
import { t } from "../texts";
import { client } from "./engine";
import type { StepValues } from "./jobs";
import { size } from "./setup";

/** What the engine has to download before these songs can be made: told before it happens. */
export function Downloads(props: { languages: readonly (readonly [string, string])[]; settings: StepValues; link: boolean }) {
  const [missing, setMissing] = createSignal<readonly EngineDownload[]>([]);
  const questions = createMemo(() => {
    const { separate, lyrics, align } = props.settings;
    const choices = new Set(props.languages.map(([language, language2]) =>
      JSON.stringify({
        language, language2, separate: separate?.engine, lyrics: lyrics?.source, model: lyrics?.model, align: align?.engine, youtube: props.link,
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
  return (
    <Show when={missing().length}>
      <div class="downloads">
        <span class="label">{t("set.downloads")}</span>
        <ul>
          <For each={missing()} keyed={(part) => part.id}>
            {(part) => (
              <li class="small" data-download={part().id}>
                {part().name} <span class="muted">· {size(part().bytes / 1e6)} · {t("setup.licence", part().licence)}</span>
                <Show when={part().non_commercial}> <span class="chip wide-chip">{t("setup.non_commercial")}</span></Show>
              </li>
            )}
          </For>
        </ul>
      </div>
    </Show>
  );
}

/** Each once, whatever number of songs needs it. */
async function look(questions: string): Promise<EngineDownload[]> {
  const engine = client();
  if (!engine || !questions) return [];
  const answers = await Promise.all(questions.split("\n").map((choices) => engine.getDownloads(JSON.parse(choices) as SongChoices)));
  const all = answers.flatMap((answer) => answer.downloads).filter((part) => !part.installed);
  return [...new Map(all.map((part) => [part.id, part])).values()];
}
