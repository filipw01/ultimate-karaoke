/** The singing sessions, and what is asked about them. */
import type { SessionsHost } from "@uk/sofa";
import { createSignal, flush } from "solid-js";
import { attempt, hostOf, setView } from "../app-state";
import { type SessionsChanged_Serialize as SessionsChanged, commands, events } from "../bindings";
import { party } from "./state";

const [sessions, setSessions] = createSignal<SessionsChanged | undefined>(undefined);
/** The question before the evening ends. */
const [asksEnd, askEnd] = createSignal(false);
/** The question before this singer is removed. */
const [asksRemove, askRemove] = createSignal<string | undefined>(undefined);
/** The question before this past session is removed. */
const [asksRemoveSession, askRemoveSession] = createSignal<number | undefined>(undefined);
/** Something an evening leaves behind is still there (docs/ui, rule 20), also when nothing was sung. */
export const canEnd = () => party().leftOver || !!sessions()?.open;
export { askEnd, askRemove, askRemoveSession, asksEnd, asksRemove, asksRemoveSession, sessions };

export async function startSessions() {
  const show = (next: SessionsChanged | null) => {
    if (next) setSessions(next);
    flush();
  };
  await events.sessionsChanged.listen(({ payload }) => show(payload as SessionsChanged));
  // Here or on a phone: its own page is on the TV until somebody goes elsewhere (docs/ui, rule 19)
  await events.eveningEnded.listen(({ payload }) => {
    askEnd(false);
    askRemove(undefined);
    askRemoveSession(undefined);
    setView("sessions", { evening: payload, ended: true });
    flush();
  });
  show(((await attempt(commands.sessions())) ?? null) as SessionsChanged | null);
}

export const sessionsHost = hostOf<SessionsHost>({
  setSingerName: commands.setSingerName,
  summaryOf: commands.sessionSummary,
  scoreLines: commands.scoreLines,
});
