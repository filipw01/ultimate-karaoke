import { Show, createSignal } from "solid-js";
import { appName, attempt, info } from "./app-state";
import { commands, events } from "./bindings";
import { isSinging } from "./party/state";
import { t } from "./texts";
import { Dialog } from "./ui/dialog";
import { Icon } from "./ui/icon";

const [fault, setFault] = createSignal<string | undefined>(undefined);
const known = new Set<string>();

/** Each one once, however often it comes again. */
function tell(what: string) {
  if (known.has(what)) return false;
  known.add(what);
  setFault((now) => now ?? what);
  return true;
}

function ofThePage(error: unknown, message = String(error)) {
  // The browser only puts off a measurement to the next frame
  if (message.startsWith("ResizeObserver loop")) return;
  const stack = error instanceof Error ? error.stack : undefined;
  const what = stack ? `${message}\n${stack}` : message;
  if (tell(what)) void commands.logPageFault(what).catch(() => {});
}

export async function startFaults() {
  window.addEventListener("error", (event) => event.message && ofThePage(event.error, event.message));
  window.addEventListener("unhandledrejection", (event) => ofThePage(event.reason));
  await events.fault.listen(({ payload }) => void tell(payload.what));
  await events.areYouThere.listen(() => void commands.pageAnswers());
  await commands.watchPage();
}

/** Something failed that should not be able to. Not over a song: the window may be the singers' screen. */
export function FaultOnWindow() {
  const details = () => `${appName()} ${info()?.version}\n${fault()}`;
  return (
    <Show when={!isSinging() && fault()}>
      <Dialog class="ukc-dialog failure" title={t("bug.title")} close={() => setFault(undefined)}>
        <div class="body">
          <p>{t("bug.keeps_running")}</p>
          <details>
            <summary class="muted small">{t("window.show_details")}</summary>
            <pre>{details()}</pre>
          </details>
          <div class="row-of-buttons wrap">
            <button type="button" class="button" onClick={() => void attempt(navigator.clipboard.writeText(details()))}>
              <Icon name="copy" class="md" />
              {t("window.copy_details")}
            </button>
            <button type="button" class="button" onClick={() => void attempt(commands.openLogFolder())}>{t("window.open_log_folder")}</button>
          </div>
        </div>
      </Dialog>
    </Show>
  );
}
