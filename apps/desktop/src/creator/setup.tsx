import type { SetupEvent, SetupStatus, SetupStep } from "@uk/engine-client";
import { type DownloadRow, DownloadRows } from "@uk/editor/download-rows";
import { fades, moveByArrows } from "@uk/sofa";
import { Show, createSignal, flush } from "solid-js";
import { workshopTheme } from "../app-state";
import { type TextKey, t } from "../texts";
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
/** What was missing when the button was pressed: the whole of the progress. */
const [asked, setAsked] = createSignal<readonly Part[]>([]);

export const missing = (): Part[] => {
  const now = status();
  return now ? PARTS.filter((part) => !now[part.step]) : [];
};

/** How far all of it is, in MB. undefined: nothing is on its way. */
export function setupProgress(): { done: number; of: number; percent: number } | undefined {
  if (!downloading()) return undefined;
  const of = sum(asked());
  const done = asked().reduce((mb, part) => mb + part.size * shareOf(steps().get(part.step)), 0);
  return { done, of, percent: of ? Math.floor((100 * done) / of) : 0 };
}
const sum = (parts: readonly Part[]) => parts.reduce((mb, part) => mb + part.size, 0);
const shareOf = (event: SetupEvent | undefined) => (event?.type === "done" ? 1 : event?.type === "progress" ? percentOf(event) / 100 : 0);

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
  setAsked(missing());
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

function rowOf(part: Part): DownloadRow {
  const event = steps().get(part.step);
  const isThere = !!status()?.[part.step] || event?.type === "done";
  const state = isThere ? "there" : event?.type === "error" ? "failed" : !downloading() ? undefined : event?.type === "progress" ? "coming" : "waiting";
  return {
    id: part.step, name: part.name, about: t(part.what), licence: part.licence, nonCommercial: !!part.limited, state,
    size: isThere ? t("setup.there") : part.size ? size(part.size) : t("setup.reinstall"), percent: percentOf(event), error: messageOf(event),
  };
}

/** First use: what is downloaded, how big it is, and under which licence. Nothing is loaded before the button. */
export function Setup() {
  let root!: HTMLDivElement;
  const isAllThere = () => status() !== undefined && missing().length === 0;
  const hasFailed = () => !downloading() && [...steps().values()].some((event) => event.type === "error" && event.step !== "");
  return (
    <div class="workshop-list setup" ref={(el) => (root = el)} onKeyDown={(event) => moveByArrows(event, root)}>
      <section class={["ukc-page", { "ukc-light": workshopTheme() === "light" }]} aria-label={t("creator.installed")}>
        <div class="ukc-card ukc-jobs">
          <div class="ukc-scroll" ref={fades}>
            <DownloadRows rows={PARTS.map(rowOf)} t={t} />
          </div>
        </div>
        <div class="ukc-side">
          <section class="ukc-card setup-about">
            <h2>{t(isAllThere() ? "setup.all_there" : "setup.title")}</h2>
            <p class="ukc-detail">{t(isAllThere() ? "setup.all_there_about" : "setup.about")}</p>
            <Show when={setupProgress()} fallback={<Show when={missing().length}><p class="setup-sum"><b>{size(sum(missing()))}</b> <span class="ukc-detail">{t("setup.to_get")}</span></p></Show>}>
              {(now) => (
                <div class="setup-sum">
                  <b>{now().percent} %</b> <span class="ukc-detail">{t("setup.progress", size(now().done), size(now().of))}</span>
                  <span class="uke-progress" role="progressbar" aria-label={t("setup.downloading")} aria-valuemin={0} aria-valuemax={100} aria-valuenow={now().percent}>
                    <span style={{ width: `${now().percent}%` }} />
                  </span>
                </div>
              )}
            </Show>
            <Show when={status()?.missing_packages.length}>
              <p class="ukc-detail bad" role="alert">{t("setup.packages", status()!.missing_packages.join(", "))}</p>
            </Show>
            <Show when={steps().get("")}>{(lost) => <p class="ukc-detail bad" role="alert">{messageOf(lost())}</p>}</Show>
            <Show when={hasFailed()}><p class="ukc-detail bad" role="alert">{t("setup.failed_some")}</p></Show>
            <div class="ukc-acts">
              <Show when={missing().length && !downloading()}>
                <button type="button" class="ukc-pill on" data-do="download" disabled={!client()} onClick={download}>{t("setup.download", size(sum(missing())))}</button>
              </Show>
              <button type="button" class="ukc-pill" data-do="later" onClick={() => setSetupOpen(false)}>
                {t(downloading() ? "setup.hide" : missing().length ? "setup.later" : "window.close")}
              </button>
            </div>
            <Show when={missing().some((part) => part.limited)}>
              <p class="ukc-detail setup-limited">{t("setup.limited_about")}</p>
            </Show>
          </section>
        </div>
      </section>
    </div>
  );
}

const messageOf = (event: SetupEvent | undefined) => (event && event.type !== "complete" ? event.message : "");
const percentOf = (event: SetupEvent | undefined) => (event && event.type !== "complete" ? (event.percent ?? 0) : 0);
