import type { SetupEvent, SetupStatus, SetupStep } from "@uk/engine-client";
import { For, Match, Show, Switch, createSignal, flush } from "solid-js";
import { type TextKey, t } from "../texts";
import { Icon } from "../ui/icon";
import { client } from "./engine";
import { editing, setSetupOpen } from "./state";

type Part = { step: SetupStep; name: string; what: TextKey; size: number; licence: string; limited?: boolean };

/**
 * What the engine needs (creator/docs/architecture/ai-models.md), with its size in MB and its licence. The licences were
 * read on the pages the files come from, in December 2026.
 */
export const PARTS: readonly Part[] = [
  { step: "ffmpeg", name: "ffmpeg", what: "setup.what_ffmpeg", size: 0, licence: "LGPL / GPL" },
  { step: "demucs", name: "Demucs v4", what: "setup.what_demucs", size: 80, licence: "MIT" },
  { step: "whisperx", name: "Whisper medium", what: "setup.what_whisper", size: 1500, licence: "MIT" },
  { step: "wav2vec2", name: "wav2vec 2.0", what: "setup.what_wav2vec2", size: 360, licence: "MIT" },
  { step: "aligner", name: "Tune Studio aligner", what: "setup.what_aligner", size: 1200, licence: "CC BY-NC 4.0", limited: true },
  { step: "pitch", name: "FCPE", what: "setup.what_pitch", size: 48, licence: "MIT" },
  { step: "notes", name: "GAME", what: "setup.what_notes", size: 362, licence: "CC BY-NC-SA 4.0", limited: true },
];

const [status, setStatus] = createSignal<SetupStatus | undefined>(undefined);
const [steps, setSteps] = createSignal<ReadonlyMap<string, SetupEvent & { step: string }>>(new Map());
const [downloading, setDownloading] = createSignal(false);

export const missing = (): Part[] => {
  const now = status();
  return now ? PARTS.filter((part) => !now[part.step]) : [];
};

let offered = false;

/** Asks what is there. If something is missing, the page opens by itself: once, and not over an open song. */
export async function lookAtSetup(first: boolean) {
  const engine = client();
  if (!engine || downloading()) return;
  try {
    setStatus(await engine.checkSetupStatus());
    flush();
    if (!first || offered || missing().length === 0 || editing()) return;
    offered = true;
    setSetupOpen(true);
  } catch {
    // The engine is gone again; it says so itself
  }
}

function download() {
  const engine = client();
  if (!engine) return;
  setSteps(new Map());
  setDownloading(true);
  engine.streamSetupDownload((event) => {
    if (event.type === "complete" || event.step === "") {
      setDownloading(false);
      flush();
      if (event.type !== "complete") setSteps((all) => new Map(all).set("", event));
      return void lookAtSetup(false);
    }
    setSteps((all) => new Map(all).set(event.step, event));
  });
}

export const size = (mb: number) => (mb >= 1000 ? `${(mb / 1000).toFixed(1)} GB` : `${Math.round(mb)} MB`);

/** First use: what is downloaded, how big it is, and under which licence. Nothing is loaded before the button. */
export function Setup() {
  const last = (part: Part) => steps().get(part.step);
  const total = () => missing().reduce((sum, part) => sum + part.size, 0);
  return (
    <div class="creator setup">
      <section class="card">
        <span class="title">{t("setup.title")}</span>
        <p class="muted">{t("setup.about")}</p>
        <ul class="parts">
          <For each={PARTS} keyed={(part) => part.step}>
            {(part) => (
              <li data-part={part().step}>
                <Switch fallback={<Icon name="schedule" />}>
                  <Match when={status()?.[part().step]}><Icon name="checkCircle" class="good" /></Match>
                  <Match when={last(part())?.type === "error"}><Icon name="warning" class="bad" /></Match>
                </Switch>
                <div>
                  <strong>{part().name}</strong> <span class="muted small">{t(part().what)}</span>
                  <div class="small">
                    {t("setup.licence", part().licence)}
                    <Show when={part().limited}> <span class="chip wide-chip">{t("setup.non_commercial")}</span></Show>
                  </div>
                  <Show when={last(part())?.type === "error"}><p class="small bad">{messageOf(last(part()))}</p></Show>
                  <Show when={downloading() && last(part())?.type === "progress"}>
                    <span class="progress"><span style={{ width: `${percentOf(last(part()))}%` }} /></span>
                  </Show>
                </div>
                <span class="muted small">
                  {status()?.[part().step] ? t("setup.there") : part().size ? size(part().size) : t("setup.reinstall")}
                </span>
              </li>
            )}
          </For>
        </ul>
        <Show when={status()?.missing_packages.length}>
          <p class="bad">{t("setup.packages", status()!.missing_packages.join(", "))}</p>
        </Show>
        <Show when={steps().get("")}>{(lost) => <p class="bad">{messageOf(lost())}</p>}</Show>
        <Show when={missing().some((part) => part.limited)}>
          <p class="small">{t("setup.limited_about")}</p>
        </Show>
        <div class="foot">
          <button type="button" class="button" data-do="later" onClick={() => setSetupOpen(false)}>
            {t(missing().length ? "setup.later" : "window.close")}
          </button>
          <Show when={missing().length}>
            <button type="button" class="button go" data-do="download" disabled={downloading() || !client()} onClick={download}>
              {downloading() ? t("setup.downloading") : t("setup.download", size(total()))}
            </button>
          </Show>
        </div>
      </section>
    </div>
  );
}

const messageOf = (event: SetupEvent | undefined) => (event && event.type !== "complete" ? event.message : "");
const percentOf = (event: SetupEvent | undefined) => (event && event.type !== "complete" ? (event.percent ?? 0) : 0);
