/** Downloads somebody said yes to, one after another, and the question before them. The engine fetches nothing by itself. */

import { type DownloadRow, DownloadRows } from "@uk/editor/download-rows";
import { type EngineClient, type EngineDownload, EngineError, type StopStream } from "@uk/engine-client";
import { Show, createSignal, flush } from "solid-js";
import { say, tip } from "../app-state";
import { t } from "../texts";
import { Dialog } from "../ui/dialog";
import { Icon } from "../ui/icon";
import { rowOf, sizeOf } from "./downloads";
import { client } from "./engine";

/** In this order; the first one is on its way. */
const [wanted, setWanted] = createSignal<readonly EngineDownload[]>([]);
const [got, setGot] = createSignal<ReadonlySet<string>>(new Set());
const [percent, setPercent] = createSignal(0);
/** Why they did not come, by id, until they are asked for again. */
const [failures, setFailures] = createSignal<ReadonlyMap<string, string>>(new Map());
export { got, percent, wanted };

let stop: StopStream | undefined;
const waiting = new Set<() => void>();

/** Yes to these. They are fetched in the background. */
export function agree(parts: readonly EngineDownload[]) {
  const working = wanted().length > 0;
  const added = parts.filter((part) => !part.installed && !wanted().some((other) => other.id === part.id));
  if (!added.length) return;
  setGot((all) => new Set([...all].filter((id) => !added.some((part) => part.id === id))));
  setFailures((all) => new Map([...all].filter(([id]) => !added.some((part) => part.id === id))));
  setWanted((all) => [...all, ...added]);
  flush();
  if (!working) void fetchAll();
}

async function fetchAll() {
  for (let part = wanted()[0]; part; part = wanted()[0]) {
    const error = await fetchOne(part);
    const { id, name } = part;
    if (error === undefined) setGot((all) => new Set(all).add(id));
    else if (stop) {
      setFailures((all) => new Map(all).set(id, error));
      // The question is over the notices, and says it itself
      if (!offered().some((other) => other.id === id)) say("Warning", () => t("creator.download_failed", name), error);
    }
    stop = undefined;
    setWanted((all) => all.filter((other) => other.id !== id));
    flush();
    for (const look of [...waiting]) look();
  }
}

/** Undefined, or why it did not come. */
function fetchOne(part: EngineDownload): Promise<string | undefined> {
  setPercent(0);
  flush();
  return new Promise((done) => {
    const end = client()?.streamDownload(part.id, (event) => {
      if (event.phase === "download") return void setPercent(event.percent);
      done(event.phase === "error" ? event.message : undefined);
    });
    stop = () => {
      stop = undefined;
      end?.();
      done("");
    };
    if (!end) done(t("creator.engine_gone"));
  });
}

/** The songs that wait for them need attention then. */
export function stopFetching() {
  setWanted((all) => all.slice(0, 1));
  flush();
  stop?.();
}

/** What is on its way, wherever the yes was said. */
export function Fetching() {
  return (
    <Show when={wanted()[0]}>
      {(part) => (
        <section class="fetching" data-fetching={part().id}>
          <span class="two-lines">
            <strong class="ellipsis" title={tip(part().name)}>{t("creator.downloading", part().name)}</strong>
            <span class="small muted">
              {percent()} % · {sizeOf([part()])}
              <Show when={wanted().length > 1}> · {t("creator.more", wanted().length - 1)}</Show>
            </span>
          </span>
          <span class="progress" role="progressbar" aria-label={part().name} aria-valuemin={0} aria-valuemax={100} aria-valuenow={percent()}>
            <span style={{ width: `${percent()}%` }} />
          </span>
          <button type="button" class="icon-button" title={tip(t("creator.stop_download"))} aria-label={t("creator.stop_download")} onClick={stopFetching}>
            <Icon name="close" class="md" />
          </button>
        </section>
      )}
    </Show>
  );
}

// --- The question, where something other than a queued song needs a download ---

const [offered, setOffered] = createSignal<readonly EngineDownload[]>([]);
let answer: { promise: Promise<boolean>; resolve: (there: boolean) => void } | undefined;

/** True once all of it is there. Who asks while the question is open gets the same answer. */
export function offer(parts: readonly EngineDownload[]): Promise<boolean> {
  const added = parts.filter((part) => !offered().some((other) => other.id === part.id));
  // The engine lacks them, whatever came earlier: somebody may have deleted it since
  setGot((all) => new Set([...all].filter((id) => !added.some((part) => part.id === id))));
  setFailures((all) => new Map([...all].filter(([id]) => !added.some((part) => part.id === id))));
  setOffered((all) => [...all, ...added]);
  flush();
  answer ??= Promise.withResolvers<boolean>();
  return answer.promise;
}

function close(there: boolean) {
  setOffered([]);
  flush();
  answer?.resolve(there);
  answer = undefined;
}

export function DownloadOffer() {
  const [asked, setAsked] = createSignal(false);
  const isComing = () => offered().some((part) => wanted().some((other) => other.id === part.id));
  const accept = async () => {
    const parts = offered();
    setAsked(true);
    agree(parts.filter((part) => !got().has(part.id)));
    await new Promise<void>((done) => {
      const look = () => {
        if (isComing()) return;
        waiting.delete(look);
        done();
      };
      waiting.add(look);
      look();
    });
    setAsked(false);
    if (offered().length && parts.every((part) => got().has(part.id))) close(true);
  };
  const row = (part: EngineDownload): DownloadRow => {
    if (wanted()[0]?.id === part.id) return rowOf(part, { state: "coming", percent: percent() });
    if (wanted().some((other) => other.id === part.id)) return rowOf(part, { state: "waiting" });
    if (got().has(part.id)) return rowOf(part, { state: "there" });
    const error = failures().get(part.id);
    return rowOf(part, error === undefined ? {} : { state: "failed", error });
  };
  const left = () => offered().filter((part) => !got().has(part.id));
  const decline = () => {
    // What a song in the queue waits for goes on
    if (asked() && wanted().every((part) => offered().some((other) => other.id === part.id))) stopFetching();
    close(false);
  };
  return (
    <Show when={offered().length}>
      <Dialog class="ukc-dialog offer" title={t("editor.download_title")} close={decline}>
        <div class="ukc-body">
          <p class="muted">{t("editor.download_about")}</p>
          <DownloadRows rows={offered().map(row)} t={t} />
        </div>
        <div class="ukc-foot">
          <button type="button" class="button" onClick={decline}>{t("window.cancel")}</button>
          <button type="button" class="button go" data-do="accept" disabled={asked()} onClick={() => void accept()}>
            {asked() ? t("setup.downloading") : t("setup.download", sizeOf(left()))}
          </button>
        </div>
      </Dialog>
    </Show>
  );
}

/** Somebody said no to a download. */
export class Declined extends Error {}

const reasonOf = (error: unknown) => (error instanceof EngineError ? error.detail : error instanceof Error ? error.message : String(error));

/** Asks the engine; if it needs a download for the answer, somebody is asked for that, and then the engine again. */
export async function withOffer<T>(engine: EngineClient, question: (engine: EngineClient) => T | Promise<T>): Promise<T> {
  try {
    return await question(engine);
  } catch (error) {
    // Also of a stream, which has no status
    const { downloads } = error as { downloads?: readonly EngineDownload[] };
    if (!downloads?.length) throw error;
    if (!(await offer(downloads))) throw new Declined(reasonOf(error));
    return question(engine);
  }
}
