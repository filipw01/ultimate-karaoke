import type { Doubt } from "@uk/engine-client";
import { Match, Show, Switch, createMemo } from "solid-js";
import { tip } from "../app-state";
import type { SongRow } from "../bindings";
import { minutes } from "../format";
import { t } from "../texts";
import { Icon } from "../ui/icon";
import { type Job, doubtsIn } from "./jobs";
import { jobOfSong } from "./state";

/** "Lyrics · 40 %" */
export const stepText = (job: Job) =>
  job.step ? `${t(`step.${job.step}`)}${job.percent === undefined ? "" : ` · ${Math.round(job.percent)} %`}` : t("creator.starts");

/** In plain words; where only the engine knows, its own. */
export const reasonText = (job: Job) => {
  const why = job.reason === "download" && WHY.find((code) => code === job.item.reason);
  return t(why ? `sofa.make_why_${why}` : `fix.reason_${job.reason ?? "other"}`);
};
/** Why a download failed, in the words the phone has for it. */
const WHY = ["bot", "private", "age", "country", "live", "removed", "offline", "disk"] as const;
export const shortReason = (job: Job) =>
  job.reason === "other" && job.step ? `${t(`step.${job.step}`)}: ${job.error}` : reasonText(job);

/** Whose chart it is, when it is not the engine's. */
export function usdbText({ steps }: Job["item"]): string | undefined {
  const usdb = steps.find((step) => step.usdb)?.usdb;
  return usdb && (usdb.shift_ms ? t("creator.from_usdb_moved", usdb.shift_ms / 1000) : t("creator.from_usdb"));
}

const MOST_LINES = 12;

/** One line for each kind. */
export function lookText(doubts: readonly Doubt[]): string {
  const lines = doubts.flatMap((doubt) => (doubt.kind === "long" || doubt.kind === "unsure" ? [doubt.line] : []));
  return [
    ...doubts.map((doubt) =>
      doubt.kind === "lyrics" ? t("fix.other_lyrics", `${doubt.artist} – ${doubt.title}`)
        : doubt.kind === "unsung" ? t("fix.look_unsung", minutes(Math.round(doubt.startMs / 1000)))
          : undefined),
    lines.length > 0 && t("fix.look_lines", `${lines.slice(0, MOST_LINES).join(", ")}${lines.length > MOST_LINES ? " …" : ""}`),
  ].filter(Boolean).join("\n");
}

export function Progress(props: { job: Job }) {
  return (
    <span
      class={["progress", { unknown: props.job.percent === undefined }]}
      role="progressbar"
      aria-label={stepText(props.job)}
      aria-valuenow={props.job.percent === undefined ? undefined : Math.round(props.job.percent)}
    >
      <span style={{ width: `${props.job.percent ?? 100}%` }} />
    </span>
  );
}

/** A song is a draft or it is done; what the engine does with it just now is said instead. */
export function StatusCell(props: { song: SongRow | undefined }) {
  const job = createMemo(() => jobOfSong(props.song?.id));
  return (
    <span class="cell status-cell">
      <Switch>
        <Match when={job()?.state === "running"}>
          <span class="ellipsis">{stepText(job()!)}</span>
          <Progress job={job()!} />
        </Match>
        <Match when={job()?.state === "queued"}>
          <Icon name="schedule" class="md" />
          <span class="ellipsis">{t(job()!.reason === "missing" ? "creator.waits_download" : "creator.queued")}</span>
        </Match>
        <Match when={job()?.state === "attention"}>
          <Icon name="warning" class="md bad" />
          <span class="ellipsis" title={tip(shortReason(job()!))}>
            {job()!.reason === "missing" ? reasonText(job()!) : job()!.step ? t("creator.failed_at", t(`step.${job()!.step!}`)) : t("creator.needs_attention")}
          </span>
        </Match>
        <Match when={props.song}>
          {(song) => (
            <Show when={song().chart}>
              <span class={{ draft: song().isDraft }}>{t(song().isDraft ? "creator.draft" : "creator.done")}</span>
              <Show when={job() && doubtsIn(job()!.item).length > 0}>
                <span title={tip(lookText(doubtsIn(job()!.item)))}><Icon name="warning" class="md bad" /></span>
              </Show>
            </Show>
          )}
        </Match>
      </Switch>
    </span>
  );
}
