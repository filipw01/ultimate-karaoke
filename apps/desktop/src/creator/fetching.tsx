/** Downloads somebody said yes to, one after another, and the question before them. The engine fetches nothing by itself. */

import { type EngineClient, type EngineDownload, EngineError, type StopStream, openStream } from "@uk/engine-client";
import { Show, createSignal, flush } from "solid-js";
import { say, tip } from "../app-state";
import { t } from "../texts";
import { Dialog } from "../ui/dialog";
import { Icon } from "../ui/icon";
import { Parts, sizeOf } from "./downloads";
import { client, engine } from "./engine";

/** In this order; the first one is on its way. */
const [wanted, setWanted] = createSignal<readonly EngineDownload[]>([]);
const [got, setGot] = createSignal<ReadonlySet<string>>(new Set());
const [percent, setPercent] = createSignal(0);
export { got, wanted };

type Progress = { phase: "download"; percent: number } | { phase: "done" } | { phase: "error"; message: string };

let stop: StopStream | undefined;
const waiting = new Set<() => void>();

/** Yes to these. They are fetched in the background. */
export function agree(parts: readonly EngineDownload[]) {
  const working = wanted().length > 0;
  const added = parts.filter((part) => !part.installed && !wanted().some((other) => other.id === part.id));
  if (!added.length) return;
  setGot((all) => new Set([...all].filter((id) => !added.some((part) => part.id === id))));
  setWanted((all) => [...all, ...added]);
  flush();
  if (!working) void fetchAll();
}

async function fetchAll() {
  for (let part = wanted()[0]; part; part = wanted()[0]) {
    const error = await fetchOne(part);
    const { id, name } = part;
    if (error === undefined) setGot((all) => new Set(all).add(id));
    else if (stop) say("Warning", t("creator.download_failed", name), error);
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
  const port = client() && engine()?.port;
  return new Promise((done) => {
    const gone = t("creator.engine_gone");
    const end = port
      ? openStream<Progress>(`http://127.0.0.1:${port}/api/setup/downloads/${encodeURIComponent(part.id)}`, {
          onEvent: (event) => {
            if (event.phase === "download") return void setPercent(event.percent);
            done(event.phase === "error" ? event.message : undefined);
          },
          isLast: (event) => event.phase !== "download",
          lost: { phase: "error", message: gone },
        })
      : () => {};
    stop = () => {
      stop = undefined;
      end();
      done("");
    };
    if (!port) done(gone);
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
        <section class="card now" data-fetching={part().id}>
          <div class="setting">
            <strong class="ellipsis" title={tip(part().name)}>{t("creator.downloading", part().name)}</strong>
            <button type="button" class="icon-button" title={tip(t("creator.stop_download"))} aria-label={t("creator.stop_download")} onClick={stopFetching}>
              <Icon name="close" class="md" />
            </button>
          </div>
          <div class="setting small">
            <span>{sizeOf([part()])} · {percent()} %</span>
            <Show when={wanted().length > 1}><span class="muted">{t("creator.more", wanted().length - 1)}</span></Show>
          </div>
          <span class="progress"><span style={{ width: `${percent()}%` }} /></span>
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
  setOffered((all) => [...all, ...parts.filter((part) => !all.some((other) => other.id === part.id))]);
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
    agree(parts);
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
  return (
    <Show when={offered().length}>
      <Dialog class="offer" title={t("fix.reason_missing")} close={() => close(false)}>
        <div class="body">
          <Parts parts={offered()} />
          <Fetching />
        </div>
        <div class="foot">
          <button type="button" class="button" onClick={() => close(false)}>{t("window.cancel")}</button>
          <button type="button" class="button go" data-do="accept" disabled={asked()} onClick={() => void accept()}>
            {asked() ? t("setup.downloading") : t("setup.download", sizeOf(offered()))}
          </button>
        </div>
      </Dialog>
    </Show>
  );
}

/** Somebody said no to a download. */
export class Declined extends Error {}

const FIRST = "To go on, this has to be downloaded first:";

/** Asks the engine; if it needs a download for the answer, somebody is asked for that, and then the engine again. */
export async function withOffer<T>(engine: EngineClient, question: (engine: EngineClient) => T | Promise<T>): Promise<T> {
  try {
    return await question(engine);
  } catch (error) {
    if (!(error instanceof EngineError) || error.status !== 409 || !error.detail.startsWith(FIRST)) throw error;
    // The answer names them; the client does not pass on its list
    const { downloads } = await engine.getDownloads();
    const parts = downloads.filter((part) => !part.installed && error.detail.includes(`${part.name} (`));
    if (parts.length && !(await offer(parts))) throw new Declined(error.detail);
    return question(engine);
  }
}
