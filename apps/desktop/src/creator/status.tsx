import { Match, Show, Switch, createMemo } from "solid-js";
import { tip } from "../app-state";
import type { SongRow } from "../bindings";
import { t } from "../texts";
import { Icon } from "../ui/icon";
import type { Job } from "./jobs";
import { jobOfSong } from "./state";

/** "Lyrics · 40 %" */
export const stepText = (job: Job) =>
  job.step ? `${t(`step.${job.step}`)}${job.percent === undefined ? "" : ` · ${Math.round(job.percent)} %`}` : t("creator.starts");

/** In plain words; where only the engine knows, its own. */
export const reasonText = (job: Job) => t(`fix.reason_${job.reason ?? "other"}`);
export const shortReason = (job: Job) =>
  job.reason === "other" && job.step ? `${t(`step.${job.step}`)}: ${job.error}` : reasonText(job);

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
          <span class="ellipsis">{t("creator.queued")}</span>
        </Match>
        <Match when={job()?.state === "attention"}>
          <Icon name="warning" class="md bad" />
          <span class="ellipsis" title={tip(shortReason(job()!))}>
            {job()!.step ? t("creator.failed_at", t(`step.${job()!.step!}`)) : t("creator.needs_attention")}
          </span>
        </Match>
        <Match when={props.song}>
          {(song) => (
            <Show when={song().chart}>
              <span class={{ draft: song().isDraft }}>{t(song().isDraft ? "creator.draft" : "creator.done")}</span>
            </Show>
          )}
        </Match>
      </Switch>
    </span>
  );
}
