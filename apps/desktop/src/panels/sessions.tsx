/** The place "Singing sessions", and the questions of the TV before something goes for good (docs/ui, rules 19, 22 and 24). */
import { Question, SessionsPage as Page, sessionName, whenText } from "@uk/sofa";
import { Show } from "solid-js";
import { attempt, page, setView, target } from "../app-state";
import { commands } from "../bindings";
import { askEnd, askRemove, askRemoveSession, asksEnd, asksRemove, asksRemoveSession, canEnd, sessions, sessionsHost } from "../party/sessions";
import { party } from "../party/state";
import { go } from "../shell/places";
import { noSound } from "../sound/audio";
import { t } from "../texts";

/** The page of the evening comes up when it has ended: the core says so. Nothing sung, no page. */
export function EndEvening() {
  return (
    <Show when={asksEnd() && canEnd()}>
      <Question
        title={t("session.end_question")}
        goes={t("session.end_goes")}
        stays={t(sessions()?.open ? "session.end_stays" : "session.end_unsung")}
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
          goes={t("tv.remove_goes")}
          stays={t("tv.remove_stays")}
          no={t("tv.remove_no")}
          yes={t("tv.remove_yes")}
          close={() => void askRemove(undefined)}
          act={() => void attempt(commands.removeSinger(name()))}
        />
      )}
    </Show>
  );
}

/** Its scores go with it. */
export function RemoveSession() {
  const session = () => sessions()?.past.find((one) => one.id === asksRemoveSession());
  const remove = async (id: number) => {
    await attempt(commands.removeSession(id));
    // Its button goes once the app has told so: whoever uses the keyboard goes on in the page
    for (let i = 0; i < 20 && sessions()?.past.some((one) => one.id === id); i++) await new Promise((done) => setTimeout(done, 20));
    if (document.activeElement === document.body) document.querySelector<HTMLElement>(".ukp-evening[aria-current]")?.focus();
  };
  return (
    <Show when={session()}>
      {(session) => (
        <Question
          title={t("session.remove_question", sessionName(t, session()))}
          about={whenText(t, session(), session().songs)}
          goes={t("session.remove_goes")}
          stays={t("session.remove_stays")}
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
  const shown = () => target("sessions");
  return (
    <Show when={sessions()} fallback={<p>{noSound()}</p>}>
      {(view) => (
        <Page
          page={page}
          view={view()}
          host={sessionsHost}
          evening={shown().evening}
          choose={(evening) => setView("sessions", { evening })}
          ended={shown().ended && typeof shown().evening === "number" ? (shown().evening as number) : undefined}
          done={() => go("sing")}
          askEnd={() => void askEnd(true)}
          askRemove={(id) => void askRemoveSession(id)}
          toSongs={() => go("songs")}
        />
      )}
    </Show>
  );
}
