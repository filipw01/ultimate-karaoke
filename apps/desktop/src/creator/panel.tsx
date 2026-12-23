import { Workshop, type WorkshopAction, type WorkshopGroup, type WorkshopJob } from "@uk/creator-panels";
import { Match, Show, Switch, createSignal } from "solid-js";
import { attempt } from "../app-state";
import { commands } from "../bindings";
import { go } from "../shell/places";
import { select } from "../library/state";
import { t } from "../texts";
import { engine } from "./engine";
import { Fetching } from "./fetching";
import { type Job, STEPS, doubtsIn, pendingId } from "./jobs";
import { adding, edit, jobsOf, openAdd, openSession, pause, queue, remove, setFixing, setSetupOpen } from "./state";
import { setStartOpen } from "./panels";
import { missing } from "./setup";
import { lookText, shortReason, stepText } from "./status";

const [browsing, browse] = createSignal(false);
export { browsing, browse };

function jobRow(job: Job): WorkshopJob {
  const id = job.item.id;
  const choose = () => select(job.song?.id ?? pendingId(id));
  const open = () => {
    choose();
    if (job.state === "attention") setFixing([id]);
    else if (job.song) void edit(job.song);
    else openSession(id, { artist: job.item.artist ?? "", title: job.item.title || job.name });
  };
  const actions: WorkshopAction[] = [];
  if (job.state === "done") actions.push({ label: t("book.edit"), run: open });
  const doubts = doubtsIn(job.item);
  if (job.state === "attention" || doubts.length) actions.push({ label: t("fix.title"), run: () => setFixing([id]) });
  if (job.state !== "running") actions.push({ label: t("creator.remove"), run: () => void remove([id]) });
  return {
    id,
    name: job.name,
    actions,
    select: job.state === "attention" || job.state === "done" ? open : choose,
    detail:
      job.state === "attention"
        ? shortReason(job)
        : job.state === "running"
          ? stepText(job)
          : job.state === "queued"
            ? t(job.reason === "missing" ? "creator.waits_download" : "creator.queued")
            : doubts.length
              ? lookText(doubts)
              : t("creator.done"),
    ...(job.state === "running"
      ? { progress: { step: STEPS.indexOf(job.step ?? "download"), count: STEPS.length, percent: job.percent ?? null } }
      : {}),
  };
}

export function WorkshopPage() {
  const groups = (): WorkshopGroup[] => {
    const running = jobsOf("running"),
      waiting = jobsOf("queued"),
      attention = jobsOf("attention"),
      done = jobsOf("done");
    const groups: WorkshopGroup[] = [
      {
        kind: "running",
        title: t("creator.now"),
        jobs: running.map(jobRow),
        actions:
          running.length || waiting.length || queue().paused
            ? [
                {
                  label: t(queue().paused ? "creator.continue" : "creator.pause"),
                  run: () => void pause(!queue().paused),
                },
              ]
            : [],
        notice: engine()?.makesRoom
          ? t("creator.makes_room")
          : running.length
            ? undefined
            : t(!waiting.length ? "creator.nothing" : queue().paused ? "creator.paused" : "creator.starts"),
      },
    ];
    if (attention.length)
      groups.push({
        kind: "attention",
        title: t("creator.needs_attention_n", attention.length),
        jobs: attention.map(jobRow),
        actions:
          attention.length > 1 ? [{ label: t("creator.fix_all"), run: () => setFixing(attention.map((j) => j.item.id)) }] : [],
      });
    if (waiting.length)
      groups.push({ kind: "queued", title: t("creator.waiting_n", waiting.length), jobs: waiting.map(jobRow), actions: [] });
    if (done.length)
      groups.push({
        kind: "done",
        title: t("creator.ready_n", done.length),
        jobs: done.map(jobRow),
        actions: [{ label: t("creator.clear"), tip: t("creator.clear_tip"), run: () => void remove(done.map((j) => j.item.id)) }],
      });
    return groups;
  };
  return (
    <Workshop
      title={t("tv.row_workshop")}
      groups={groups()}
      add={[
        { label: t("add.title"), primary: true, run: () => openAdd([]) },
        { label: t("create.start"), run: () => setStartOpen(true) },
        { label: t("book.edit"), run: () => browse(true) },
      ]}
      settings={
        <>
          <EngineCard />
          <Show when={adding()}>{(files) => <p>{t("creator.adding", files().done + 1, files().of)}</p>}</Show>
          <Fetching />
          <div class="ukc-actions">
            <button class="button" type="button" onClick={() => setSetupOpen(true)}>
              {t("setup.open")}
            </button>
            <button class="button" type="button" onClick={() => go("settings", { page: "making" })}>
              {t("tv.row_settings")}
            </button>
          </div>
        </>
      }
    />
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
          <span class="ellipsis">
            {t("engine.title")}: {t(`engine.state_${state()}`)}
          </span>
        </button>
        <Switch>
          <Match when={down()}>
            <button
              type="button"
              class="button go small-button"
              data-do="start-engine"
              onClick={() => void attempt(commands.startEngine())}
            >
              {t(state() === "Failed" ? "creator.restart" : "songbook.start")}
            </button>
          </Match>
          <Match when={open()}>
            <button
              type="button"
              class="button stop small-button"
              data-do="stop-engine"
              disabled={state() === "Starting" || state() === "Stopping"}
              onClick={() => void attempt(commands.stopEngine())}
            >
              {t("songbook.stop")}
            </button>
          </Match>
        </Switch>
      </div>
      <Show when={!down() && missing().length > 0}>
        <div class="setting">
          <span class="small">{t("setup.missing_n", missing().length)}</span>
          <button type="button" class="button small-button" onClick={() => setSetupOpen(true)}>
            {t("setup.open")}
          </button>
        </div>
      </Show>
      <Show when={engine()?.error}>{(error) => <pre>{error()}</pre>}</Show>
      <Show when={open() || state() === "Failed"}>
        <Show when={engine()?.memoryMb}>{(mb) => <span class="muted small">{t("engine.memory", mb())}</span>}</Show>
        <Show when={engine()?.attached}>
          <span class="muted small">{t(engine()?.byHand ? "engine.by_hand" : "engine.attached")}</span>
        </Show>
        <div>
          <button type="button" class="button plain small-button" onClick={() => void attempt(commands.openEngineLog())}>
            {t("engine.log")}
          </button>
        </div>
      </Show>
    </section>
  );
}
