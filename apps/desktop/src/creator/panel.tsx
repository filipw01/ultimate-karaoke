import type { JSX } from "@solidjs/web";
import { For, Match, Show, Switch, createMemo, createSignal } from "solid-js";
import { attempt, tip } from "../app-state";
import { commands } from "../bindings";
import { select } from "../library/state";
import { t } from "../texts";
import { Icon } from "../ui/icon";
import { engine } from "./engine";
import { Fetching } from "./fetching";
import { type Job, STEPS, doubtsIn, pendingId } from "./jobs";
import { adding, jobsOf, pause, queue, remove, setFixing, setSetupOpen } from "./state";
import { missing } from "./setup";
import { Progress, lookText, shortReason, stepText } from "./status";

/** A longer list says how many more there are: the table has them all. What is ready needs the least room. */
const MOST_ROWS: Record<Job["state"], number> = { running: 1, attention: 30, queued: 30, done: 5 };

/** The right side in Creator mode: what the engine does, what waits, what needs somebody. */
export function ProcessingPanel() {
  const running = createMemo(() => jobsOf("running"));
  const queued = createMemo(() => jobsOf("queued"));
  const attention = createMemo(() => jobsOf("attention"));
  // First those with something to look at
  const done = createMemo(() => jobsOf("done").toSorted((a, b) => Number(!doubtsIn(a.item).length) - Number(!doubtsIn(b.item).length)));
  return (
    <>
      <div class="setting">
        <span class="label">{t("creator.now")}</span>
        <Show when={running().length || queued().length || queue().paused}>
          <button type="button" class="button small-button" data-do="pause" onClick={() => void pause(!queue().paused)}>
            <Icon name={queue().paused ? "play" : "pause"} class="md" />
            {t(queue().paused ? "creator.continue" : "creator.pause")}
          </button>
        </Show>
      </div>
      <Show when={engine()?.makesRoom}>
        <p class="card small">{t("creator.makes_room")}</p>
      </Show>
      <Fetching />
      <For each={running()} keyed={(job) => job.item.id} fallback={<p class="muted">{t(idleText(queued().length))}</p>}>
        {(job) => (
          <section class="card now">
            <strong class="ellipsis">{job().name}</strong>
            <div class="setting small">
              <span>{stepText(job())}</span>
              <span class="muted">{STEPS.indexOf(job().step ?? "download") + 1} / {STEPS.length}</span>
            </div>
            <Progress job={job()} />
          </section>
        )}
      </For>
      <Show when={adding()}>{(files) => <p class="small">{t("creator.adding", files().done + 1, files().of)}</p>}</Show>

      <JobList label={t("creator.needs_attention_n", attention().length)} jobs={attention()} kind="attention">
        <Show when={attention().length > 1}>
          <button type="button" class="button small-button" onClick={() => setFixing(attention().map((job) => job.item.id))}>
            {t("creator.fix_all")}
          </button>
        </Show>
      </JobList>
      <JobList label={t("creator.waiting_n", queued().length)} jobs={queued()} kind="queued" />
      <JobList label={t("creator.ready_n", done().length)} jobs={done()} kind="done">
        <button type="button" class="button small-button" title={tip(t("creator.clear_tip"))} onClick={() => void remove(done().map((job) => job.item.id))}>
          {t("creator.clear")}
        </button>
      </JobList>

      <EngineCard />
    </>
  );
}

const idleText = (queued: number) =>
  queued === 0 ? "creator.nothing" : queue().paused ? "creator.paused" : engine()?.state === "Ready" || engine()?.state === "Busy" ? "creator.starts" : "creator.waits_for_engine";

function JobList(props: { label: string; jobs: readonly Job[]; kind: Job["state"]; children?: JSX.Element }) {
  return (
    <Show when={props.jobs.length}>
      <div class="setting">
        <span class="label">{props.label}</span>
        {props.children}
      </div>
      <div class="jobs" data-jobs={props.kind}>
        <For each={props.jobs.slice(0, MOST_ROWS[props.kind])} keyed={(job) => job.item.id}>
          {(job) => (
            <div class="entry" onPointerDown={() => select(job().song?.id ?? pendingId(job().item.id))}>
              <span class="two-lines">
                <span class="ellipsis">{job().name}</span>
                <Show when={props.kind === "attention"}>
                  <span class="small bad ellipsis" title={tip(job().error)}>{shortReason(job())}</span>
                </Show>
                <Show when={job().state === "queued" && job().reason === "missing"}>
                  <span class="small muted ellipsis">{t("creator.waits_download")}</span>
                </Show>
                <Show when={doubtsIn(job().item).length > 0}>
                  <span class="small bad ellipsis" data-look="" title={tip(lookText(doubtsIn(job().item)))}>{lookText(doubtsIn(job().item))}</span>
                </Show>
              </span>
              <Show when={props.kind === "attention" || (props.kind === "done" && doubtsIn(job().item).length > 0)}>
                <button type="button" class="icon-button" title={tip(t("fix.title"))} aria-label={t("fix.title")} onClick={() => setFixing([job().item.id])}>
                  <Icon name="build" class="md" />
                </button>
              </Show>
              <button type="button" class="icon-button" title={tip(t("creator.remove"))} aria-label={t("creator.remove")} onClick={() => void remove([job().item.id])}>
                <Icon name="close" class="md" />
              </button>
            </div>
          )}
        </For>
        <Show when={props.jobs.length > MOST_ROWS[props.kind]}>
          <p class="muted small">{t("creator.more", props.jobs.length - MOST_ROWS[props.kind])}</p>
        </Show>
      </div>
    </Show>
  );
}

/** The program that does the work: it starts with the Creator and can be stopped for its memory. */
function EngineCard() {
  const [open, setOpen] = createSignal(false);
  const state = () => engine()?.state ?? "Stopped";
  const down = () => state() === "Stopped" || state() === "Failed";
  return (
    <section class="card engine-card">
      <div class="setting">
        <button type="button" class="state" aria-expanded={open() ? "true" : "false"} onClick={() => setOpen((now) => !now)}>
          <span class={["dot", state()]} />
          <span class="ellipsis">{t("engine.title")}: {t(`engine.state_${state()}`)}</span>
        </button>
        <Switch>
          <Match when={down()}>
            <button type="button" class="button go small-button" data-do="start-engine" onClick={() => void attempt(commands.startEngine())}>
              {t(state() === "Failed" ? "creator.restart" : "songbook.start")}
            </button>
          </Match>
          <Match when={open()}>
            <button type="button" class="button stop small-button" data-do="stop-engine" disabled={state() === "Starting" || state() === "Stopping"}
              onClick={() => void attempt(commands.stopEngine())}>
              {t("songbook.stop")}
            </button>
          </Match>
        </Switch>
      </div>
      <Show when={!down() && missing().length > 0}>
        <div class="setting">
          <span class="small">{t("setup.missing_n", missing().length)}</span>
          <button type="button" class="button small-button" onClick={() => setSetupOpen(true)}>{t("setup.open")}</button>
        </div>
      </Show>
      <Show when={engine()?.error}>{(error) => <pre>{error()}</pre>}</Show>
      <Show when={open() || state() === "Failed"}>
        <Show when={engine()?.memoryMb}>{(mb) => <span class="muted small">{t("engine.memory", mb())}</span>}</Show>
        <Show when={engine()?.attached}>
          <span class="muted small">{t(engine()?.byHand ? "engine.by_hand" : "engine.attached")}</span>
        </Show>
        <div>
          <button type="button" class="button plain small-button" onClick={() => void attempt(commands.openEngineLog())}>{t("engine.log")}</button>
        </div>
      </Show>
    </section>
  );
}
