/** The place "Workshop" (docs/ui/tv-workshop-list.html): what is made, what needs somebody, and the ways to a new song. */
import { type PageAction, type PageGroup, type PageJob, type PageLine, WorkshopPage as Page } from "@uk/creator-panels";
import { fades, moveByArrows } from "@uk/sofa";
import { createMemo } from "solid-js";
import { attempt, tip, workshopTheme } from "../app-state";
import { commands } from "../bindings";
import { pictureOf } from "../library/picture";
import { result } from "../library/state";
import { go } from "../shell/places";
import { t } from "../texts";
import { sizeOf } from "./downloads";
import { engine } from "./engine";
import { percent, stopFetching, wanted } from "./fetching";
import { FixSongs } from "./fix";
import { type Job, STEPS, doubtsIn } from "./jobs";
import { startOwnFiles } from "./panels";
import { missing, setupProgress } from "./setup";
import { adding, browse, edit, fixing, jobs, jobsOf, openAdd, openSession, pause, queue, remove, setFixing, setSetupOpen } from "./state";
import { lookText, shortReason, stepText, usdbText } from "./status";
import { askNow, justAsked, orderOf, youtubeLine } from "./youtube";

const openInEditor = (job: Job) =>
  void (job.song ? edit(job.song) : openSession(job.item.id, { artist: job.item.artist ?? "", title: job.item.title || job.name }));

const removing = (job: Job): PageAction => ({
  id: "remove", label: t("creator.remove"), icon: "close", round: true, run: () => void remove([job.item.id]),
});

const jobIn = (job: Job, about: Pick<PageJob, "detail" | "actions"> & Partial<PageJob>): PageJob => ({
  id: job.item.id,
  name: job.name,
  ...(job.song && { cover: pictureOf(job.song.id) }),
  ...about,
});

const made = (job: Job) => {
  const { by, remainingSec } = orderOf(job.item.id) ?? {};
  return jobIn(job, {
    detail: [stepText(job), by && t("creator.ordered_by", by)].filter(Boolean).join(" · "),
    ...(remainingSec && { tag: t("time.minutes", Math.max(1, Math.round(remainingSec / 60))) }),
    progress: { step: STEPS.indexOf(job.step ?? "download"), count: STEPS.length, percent: job.percent ?? null },
    actions: [],
  });
};

/** The first of the line says why nothing comes, and when it goes on. */
const refused = (name: { id: string; name: string }, at: number, more: readonly PageAction[]): PageJob => ({
  ...name,
  tone: "wait",
  detail: t("sofa.make_waiting", t("creator.clock", at)),
  actions: [{ id: "ask-now", label: t("creator.ask_now"), disabled: justAsked(), run: () => askNow() }, ...more],
});

function groupsOf(): PageGroup[] {
  const { at, sessions, songs } = youtubeLine();
  // The engine calls a refused song failed while it waits. When nobody waits, what is worked on is shown as ever
  const inLine = (job: Job) => sessions.includes(job.item.id) && (at !== undefined || job.state === "attention");
  const [running, failed, queued, done] = (["running", "attention", "queued", "done"] as const).map((state) => jobsOf(state).filter((job) => !inLine(job))) as [Job[], Job[], Job[], Job[]];

  // In the order YouTube is asked for them
  const inOrder = [...sessions.flatMap((id) => jobs().filter((job) => job.item.id === id && job.state !== "done" && inLine(job))), ...songs];
  const [first, behind] = at === undefined ? [undefined, inOrder] : [inOrder[0], inOrder.slice(1)];
  const named = (one: Job | string, i: number) => (typeof one === "string" ? { id: `line-${i}`, name: one } : jobIn(one, { detail: "", actions: [] }));
  const outOf = (one: Job | string) => (typeof one === "string" ? [] : [removing(one)]);
  const isPaused = queue().paused;
  const waiting = [
    ...queued.map((job, i) =>
      jobIn(job, { detail: t(job.reason === "missing" ? "creator.waits_download" : i ? "creator.queued" : "creator.next"), actions: [removing(job)] })),
    ...behind.map((one, i): PageJob => ({ ...named(one, i + 1), detail: t(at === undefined ? "creator.queued" : "creator.waits_youtube"), actions: outOf(one) })),
  ];

  const now = [...running.map(made), ...(first !== undefined && at !== undefined ? [refused(named(first, 0), at, outOf(first))] : [])];
  const notice = engine()?.makesRoom ? t("creator.makes_room") : isPaused && (running.length || queued.length) ? t("creator.paused")
    : now.length ? undefined : !queued.length ? t("creator.nothing") : isDown() ? `${t("engine.title")}: ${t(`engine.state_${engine()?.state ?? "Stopped"}`)}` : t("creator.starts");
  const groups: PageGroup[] = [
    {
      kind: "running",
      title: t("creator.now"),
      ...(notice && { notice }),
      jobs: now,
      actions: running.length || queued.length || isPaused
        ? [{ id: "pause", label: t(isPaused ? "creator.continue" : "creator.pause"), run: () => void pause(!isPaused) }] : [],
    },
    {
      kind: "attention",
      title: t("creator.needs_you", failed.length),
      jobs: failed.map((job, i) => jobIn(job, {
        tone: "bad",
        detail: shortReason(job),
        actions: [{ id: "fix", label: t("creator.fix"), primary: !i, run: () => setFixing([job.item.id]) }, removing(job)],
      })),
      actions: failed.length > 1 ? [{ id: "fix-all", label: t("creator.fix_all"), run: () => setFixing(failed.map((job) => job.item.id)) }] : [],
    },
    { kind: "queued", title: t("creator.waiting_n", waiting.length), jobs: waiting, actions: [] },
    {
      kind: "done",
      title: t("creator.ready_n", done.length),
      jobs: done.map((job) => {
        const doubts = doubtsIn(job.item);
        return jobIn(job, {
          detail: doubts.length ? lookText(doubts) : [t("creator.done"), usdbText(job.item)].filter(Boolean).join(" · "),
          actions: [
            ...(doubts.length ? [{ id: "fix", label: t("creator.fix"), run: () => setFixing([job.item.id]) }] : []),
            { id: "edit", label: t("book.edit"), run: () => openInEditor(job) },
            removing(job),
          ],
        });
      }),
      actions: [{ id: "clear", label: t("creator.clear"), ...(tip(t("creator.clear_tip")) && { tip: t("creator.clear_tip") }), run: () => void remove(done.map((job) => job.item.id)) }],
    },
  ];
  return groups.filter((group) => group.kind === "running" || group.jobs.length);
}

const isDown = () => ["Stopped", "Failed"].includes(engine()?.state ?? "Stopped");

/** What it died of, if that is the last thing it said. Killed, it says nothing, and the end of its log is about something else. */
const lastWords = (error: string | null | undefined) => {
  const last = error?.trimEnd().split("\n").at(-1)?.trim();
  return last && !/^(\[[\d:]+\] )?(INFO|DEBUG)\b/.test(last) ? last : undefined;
};

/** The program that does the work: it starts with the Workshop and can be stopped for its memory. */
function engineLine(): PageLine {
  const { state = "Stopped", memoryMb, attached, byHand, error } = engine() ?? {};
  const log: PageAction = { id: "engine-log", label: t("creator.log"), run: () => void attempt(commands.openEngineLog()) };
  const about = [t(`engine.state_${state}`), memoryMb ? t("engine.memory", memoryMb) : undefined, attached ? t(byHand ? "engine.by_hand" : "engine.attached") : undefined, lastWords(error)];
  return {
    id: "engine",
    title: t("engine.title"),
    about: about.filter(Boolean).join(" · "),
    state: state === "Failed" ? "bad" : state === "Stopped" ? "off" : state === "Ready" || state === "Busy" ? "good" : "busy",
    actions: isDown()
      ? [log, { id: "start-engine", label: t(state === "Failed" ? "creator.restart" : "songbook.start"), primary: true, run: () => void attempt(commands.startEngine()) }]
      : [log, { id: "stop-engine", label: t("songbook.stop"), disabled: state === "Starting" || state === "Stopping", run: () => void attempt(commands.stopEngine()) }],
  };
}

function linesOf(): PageLine[] {
  const [part, ...more] = wanted();
  const files = adding();
  const lacks = missing().length;
  const coming = setupProgress();
  return [
    ...(files ? [{ id: "adding", title: t("creator.adding", files.done + 1, files.of), actions: [] }] : []),
    {
      id: "table",
      title: t("creator.table"),
      about: t("creator.table_about", result()?.total ?? 0, result()?.drafts ?? 0),
      actions: [{ id: "table", label: `${t("creator.open")} ›`, run: () => void browse(true) }],
    },
    engineLine(),
    ...(part ? [{
      id: "download",
      title: t("creator.downloading", part.name),
      about: [sizeOf([part]), `${percent()} %`, more.length ? t("creator.more", more.length) : undefined].filter(Boolean).join(" · "),
      actions: [{ id: "stop-download", label: t("creator.stop_download"), icon: "close" as const, round: true, run: stopFetching }],
    }] : []),
    { id: "how", title: t("creator.how"), about: t("creator.how_about"), actions: [{ id: "how", label: `${t("tv.row_settings")} ›`, run: () => go("settings", { page: "making" }) }] },
    {
      id: "setup",
      title: t("creator.installed"),
      ...(coming ? { about: `${t("setup.downloading")} ${coming.percent} %`, state: "busy" as const } : lacks && { about: t("setup.missing_n", lacks), state: "bad" as const }),
      actions: [{ id: "setup", label: `${t(lacks && !coming ? "setup.open" : "creator.open")} ›`, run: () => void setSetupOpen(true) }],
    },
  ];
}

export function WorkshopPage() {
  let root!: HTMLDivElement;
  const groups = createMemo(groupsOf);
  const lines = createMemo(linesOf);
  return (
    <div class="workshop-list" ref={(el) => (root = el)} onKeyDown={(event) => moveByArrows(event, root)}>
      <Page
        title={t("tv.row_workshop")}
        light={workshopTheme() === "light"}
        list={fades}
        groups={groups()}
        make={{
          title: t("sofa.make_title"),
          about: t("creator.make_about"),
          actions: [
            { id: "add", label: t("add.title"), primary: true, run: () => void openAdd([]) },
            { id: "own", label: t("create.start"), run: startOwnFiles },
          ],
        }}
        lines={lines()}
        beside={fixing() ? <FixSongs sessions={fixing()!} /> : undefined}
      />
    </div>
  );
}
