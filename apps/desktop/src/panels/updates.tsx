import { listen } from "@tauri-apps/api/event";
import { For, Show, createSignal } from "solid-js";
import { info, say, setAboutOpen } from "../app-state";
import { commands, type Offer } from "../bindings";
import { minutes } from "../format";
import { canEnd } from "../party/sessions";
import { party } from "../party/state";
import { t } from "../texts";

const key = "app-update-channel";
const [previews, setPreviews] = createSignal(false);
const [offer, setOffer] = createSignal<Offer | null>(null);
const [phase, setPhase] = createSignal<"idle" | "checking" | "current" | "downloading" | "installing" | "cancelled" | "blocked" | "failed">("idle");
interface Progress {
  downloaded: number;
  total: number | null;
  remaining_sec: number | null;
}

const [progress, setProgress] = createSignal<Progress>();
const [cancelling, setCancelling] = createSignal(false);
const downloading = () => phase() === "downloading";
const busy = () => downloading() || phase() === "checking" || phase() === "installing";
export const replacingApp = () => phase() === "installing";
const inSession = () => canEnd() || party().stage.state !== "Idle" || !!party().stage.loading;

export function startUpdates() {
  const app = info();
  if (!app?.can_update) return;
  const channel = localStorage.getItem(key);
  const on = channel === null ? app.version.includes("-") : channel === "preview";
  setPreviews(on);
  void check(true, on);
}

async function check(startup = false, channel = previews()) {
  if (busy()) return;
  setPhase("checking");
  setOffer(null);
  try {
    const next = await commands.checkAppUpdate(channel);
    setOffer(next);
    setPhase(next ? "idle" : "current");
    if (startup && next) {
      say("Info", () => t("update.available", next.version), next.notes[0] ?? "", {
        ms: 20000,
        buttons: [{ label: t("update.review"), act: () => setAboutOpen(true) }],
      });
    }
  } catch {
    // Offline starts stay quiet. About always offers a retry.
    setPhase("failed");
  }
}

async function install() {
  const next = offer();
  if (!next || busy() || inSession()) return;
  setProgress(undefined);
  setCancelling(false);
  setPhase("downloading");
  try {
    const off = await listen<Progress | null>("app-update-progress", ({ payload }) => {
      if (payload === null) setPhase("installing");
      else setProgress(payload);
    });
    try {
      const result = await commands.installAppUpdate(next.version);
      setPhase(result === "Blocked" ? "blocked" : result === "Cancelled" ? "cancelled" : "installing");
    } finally {
      off();
    }
  } catch {
    setPhase("failed");
  }
}

async function cancel() {
  setCancelling(true);
  try {
    await commands.cancelAppUpdate();
  } catch {
    // The transfer is still running. Only the install command can confirm cancellation.
    setCancelling(false);
    say("Warning", () => t("update.cancel_failed"));
  }
}

function Download() {
  const percent = () => {
    const p = progress();
    return p?.total ? Math.floor(100 * p.downloaded / p.total) : undefined;
  };
  const size = () => {
    const p = progress();
    if (!p?.downloaded) return "";
    const mb = p.downloaded / 1_000_000;
    return p.total ? t("update.size", mb, p.total / 1_000_000) : t("update.received", mb);
  };
  return (
    <>
      <div class="update-stats">
        <strong>{percent() === undefined ? t("update.downloading") : t("update.download", percent()!)}</strong>
        <span>{size()}</span>
      </div>
      <span class={["progress", { unknown: percent() === undefined }]} role="progressbar"
        aria-label={t("update.downloading")} aria-valuenow={percent()}>
        <span style={{ width: `${percent() ?? 100}%` }} />
      </span>
      <Show when={progress()?.remaining_sec}>{(seconds) =>
        <span class="muted">{t("update.eta", minutes(seconds()))}</span>
      }</Show>
      <button type="button" class="button" disabled={!progress() || cancelling()} onClick={() => void cancel()}>
        {t(cancelling() ? "update.cancelling" : "update.cancel")}
      </button>
    </>
  );
}

export function Updates() {
  return (
    <Show when={info()?.can_update}>
      <section class="app-updates">
        <label>
          <input type="checkbox" checked={previews()} disabled={busy()} onChange={(event) => {
            const on = event.currentTarget.checked;
            localStorage.setItem(key, on ? "preview" : "stable");
            setPreviews(on);
            void check(false, on);
          }} />
          {t("update.previews")}
        </label>
        <Show when={offer()}>
          <strong>{t("update.available", offer()!.version)}</strong>
          <ul><For each={offer()!.notes}>{(line) => <li>{line}</li>}</For></ul>
          <p class="muted">{t(inSession() || phase() === "blocked" ? "update.blocked" : "update.restart")}</p>
          <Show when={downloading()}><Download /></Show>
          <Show when={replacingApp()}><strong role="status">{t("update.installing")}</strong></Show>
          <Show when={phase() === "cancelled"}><p role="status">{t("update.cancelled")}</p></Show>
          <Show when={!downloading() && !replacingApp()}>
            <button type="button" class="button go" disabled={busy() || inSession()} onClick={() => void install()}>
              {t("update.now")}
            </button>
          </Show>
        </Show>
        <Show when={phase() === "failed"}><p role="alert">{t("update.failed")}</p></Show>
        <Show when={phase() === "current"}><p role="status">{t("update.current")}</p></Show>
        <Show when={!downloading() && !replacingApp()}>
          <button type="button" class="button" disabled={busy()} onClick={() => void check()}>
            {t(phase() === "checking" ? "update.checking" : "update.check")}
          </button>
        </Show>
      </section>
    </Show>
  );
}
