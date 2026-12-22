import { ScoreCharts, SessionSummary, Sessions, TITLES } from "@uk/sofa";
import { Show } from "solid-js";
import { attempt, page } from "../app-state";
import { commands } from "../bindings";
import { askEnd, asksEnd, openScores, openedScores, sessions, sessionsHost } from "../party/sessions";
import { noSound } from "../sound/audio";
import { t } from "../texts";
import { Dialog } from "../ui/dialog";
import { Panel } from "./panel";

/** The summary comes up when it has ended: the core says so. */
export function EndEvening() {
  const close = () => void askEnd(false);
  const end = () => {
    close();
    void attempt(commands.endTheEvening());
  };
  return (
    <Show when={asksEnd()}>
      <Dialog class="end-evening" title={t("session.end_question")} close={close}>
        <div class="body">
          <p>{t("session.end_detail")}</p>
          <div class="end-evening-buttons">
            <button type="button" class="button" onClick={close}>{t("session.end_not_yet")}</button>
            {/* After the dialog has given the focus to its title */}
            <button type="button" class="button go" data-do="end" ref={(element) => setTimeout(() => element.focus())} onClick={end}>
              {t("session.end")}
            </button>
          </div>
        </div>
      </Dialog>
    </Show>
  );
}

export function SessionsPanel() {
  return (
    <Panel title={t(TITLES.sessions)}>
      <Show when={sessions()} fallback={<p class="muted">{noSound()}</p>}>
        {(view) => <Sessions page={page} view={view()} host={sessionsHost} window={{ openSummary: openScores, openCharts: () => void openScores("charts"), askEnd: () => void askEnd(true) }} />}
      </Show>
    </Panel>
  );
}

/** Over the whole window, with the panel still open behind them. */
export function ScoresOnWindow() {
  const close = () => void openScores(undefined);
  const session = () => {
    const now = sessions();
    const id = openedScores();
    return now && typeof id === "number" ? [now.open, ...now.past].find((one) => one?.id === id) : undefined;
  };
  return (
    <>
      <Show when={session()}>{(session) => <SessionSummary page={page} session={session()} host={sessionsHost} close={close} />}</Show>
      <Show when={openedScores() === "charts" && sessions()}>{(view) => <ScoreCharts page={page} view={view()} host={sessionsHost} close={close} />}</Show>
    </>
  );
}
