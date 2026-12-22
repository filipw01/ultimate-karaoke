import { ScoreCharts, SessionSummary, Sessions, TITLES } from "@uk/sofa";
import { Show } from "solid-js";
import { attempt, page } from "../app-state";
import { commands } from "../bindings";
import { askEnd, askRemove, asksEnd, asksRemove, canEnd, openScores, openedScores, sessions, sessionsHost } from "../party/sessions";
import { party } from "../party/state";
import { noSound } from "../sound/audio";
import { t } from "../texts";
import { Dialog } from "../ui/dialog";
import { Panel } from "./panel";

/** A question with two answers; the focus is on the one that does it. */
function Question(props: { title: string; detail: string; no: string; yes: string; close: () => void; act: () => void }) {
  return (
    <Dialog class="question" title={props.title} close={props.close}>
      <div class="body">
        <p>{props.detail}</p>
        <div class="question-buttons">
          <button type="button" class="button" onClick={() => props.close()}>{props.no}</button>
          {/* After the dialog has given the focus to its title */}
          <button type="button" class="button go" data-do="yes" ref={(element) => setTimeout(() => element.focus())} onClick={() => (props.close(), props.act())}>
            {props.yes}
          </button>
        </div>
      </div>
    </Dialog>
  );
}

/** The summary comes up when it has ended: the core says so. Nothing sung, no summary. */
export function EndEvening() {
  return (
    <Show when={asksEnd() && canEnd()}>
      <Question
        title={t("session.end_question")}
        detail={t(sessions()?.open ? "session.end_detail" : "session.end_detail_unsung")}
        no={t("session.end_not_yet")}
        yes={t("session.end")}
        close={() => void askEnd(false)}
        act={() => void attempt(commands.endTheEvening())}
      />
    </Show>
  );
}

/** Not when a phone was quicker. */
export function RemoveSinger() {
  const name = () => party().evening.find((one) => one === asksRemove());
  return (
    <Show when={name()}>
      {(name) => (
        <Question
          title={t("tv.remove_question", name())}
          detail={t("tv.remove_detail")}
          no={t("tv.remove_no")}
          yes={t("tv.remove_yes")}
          close={() => void askRemove(undefined)}
          act={() => void attempt(commands.removeSinger(name()))}
        />
      )}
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
