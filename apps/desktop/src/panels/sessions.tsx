import { ScoreCharts, SessionSummary, Sessions, TITLES, sessionName, whenText } from "@uk/sofa";
import { Show } from "solid-js";
import { attempt, page } from "../app-state";
import { commands } from "../bindings";
import { askEnd, askRemove, askRemoveSession, asksEnd, asksRemove, asksRemoveSession, canEnd, openScores, openedScores, sessions, sessionsHost } from "../party/sessions";
import { party } from "../party/state";
import { noSound } from "../sound/audio";
import { t } from "../texts";
import { Dialog } from "../ui/dialog";

/** A question with two answers. Nothing of it can be undone, so the focus is on the one that keeps everything. */
function Question(props: { title: string; about?: string; detail: string; no: string; yes: string; close: () => void; act: () => void }) {
  return (
    <Dialog class="question" title={props.title} close={props.close}>
      <div class="body">
        <Show when={props.about}><p><strong>{props.about}</strong></p></Show>
        <p>{props.detail}</p>
        <div class="question-buttons">
          {/* After the dialog has given the focus to its title */}
          <button type="button" class="button" data-do="no" ref={(element) => setTimeout(() => element.focus())} onClick={() => props.close()}>{props.no}</button>
          <button type="button" class="button go" data-do="yes" onClick={() => (props.close(), props.act())}>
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

/** Its scores go with it (docs/ui, rule 22). */
export function RemoveSession() {
  const session = () => sessions()?.past.find((one) => one.id === asksRemoveSession());
  const remove = async (id: number) => {
    await attempt(commands.removeSession(id));
    // Its button goes once the app has told so: whoever uses the keyboard goes on in the page
    for (let i = 0; i < 20 && sessions()?.past.some((one) => one.id === id); i++) await new Promise((done) => setTimeout(done, 20));
    if (document.activeElement === document.body) document.querySelector<HTMLElement>(".sessions-page .ukd-past")?.focus();
  };
  return (
    <Show when={session()}>
      {(session) => (
        <Question
          title={t("session.remove_question", sessionName(t, session()))}
          about={whenText(t, session(), session().songs)}
          detail={t("session.remove_detail")}
          no={t("tv.remove_no")}
          yes={t("session.remove")}
          close={() => void askRemoveSession(undefined)}
          act={() => void remove(session().id)}
        />
      )}
    </Show>
  );
}

export function SessionsPage() {
  return (
    <section class="desk sessions-page" aria-label={t(TITLES.sessions)}>
      <Show when={sessions()} fallback={<p class="muted">{noSound()}</p>}>
        {(view) => <Sessions page={page} view={view()} host={sessionsHost} window={{ openSummary: openScores, openCharts: () => void openScores("charts"), askEnd: () => void askEnd(true), askRemove: (id) => void askRemoveSession(id) }} />}
      </Show>
    </section>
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
