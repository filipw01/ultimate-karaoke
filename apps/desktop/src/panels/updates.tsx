import { listen } from "@tauri-apps/api/event";
import { For, Show, createSignal } from "solid-js";
import { info, say, setAboutOpen } from "../app-state";
import { commands, type Offer } from "../bindings";
import { canEnd } from "../party/sessions";
import { party } from "../party/state";
import { t } from "../texts";

const key = "app-update-channel";
const [previews, setPreviews] = createSignal(false);
const [offer, setOffer] = createSignal<Offer | null>(null);
const [phase, setPhase] = createSignal<"idle" | "checking" | "current" | "installing" | "blocked" | "failed">("idle");
const [percent, setPercent] = createSignal(0);
const busy = () => phase() === "checking" || phase() === "installing";
export const replacingApp = () => phase() === "installing" && percent() === 100;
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
  setPercent(0);
  setPhase("installing");
  try {
    const off = await listen<number>("app-update-progress", ({ payload }) => setPercent(payload));
    try {
      if (!(await commands.installAppUpdate(next.version))) setPhase("blocked");
    } finally {
      off();
    }
  } catch {
    setPhase("failed");
  }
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
          <button type="button" class="button go" disabled={busy() || inSession()} onClick={() => void install()}>
            {phase() === "installing" ? (percent() === 100 ? t("update.installing") : t("update.download", percent())) : t("update.now")}
          </button>
        </Show>
        <Show when={phase() === "failed"}><p role="alert">{t("update.failed")}</p></Show>
        <Show when={phase() === "current"}><p role="status">{t("update.current")}</p></Show>
        <button type="button" class="button" disabled={busy()} onClick={() => void check()}>
          {t(phase() === "checking" ? "update.checking" : "update.check")}
        </button>
      </section>
    </Show>
  );
}
