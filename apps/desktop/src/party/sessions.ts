/** The singing sessions, and whose summary or which charts are open over the window. */
import type { SessionsHost } from "@uk/sofa";
import { createSignal, flush } from "solid-js";
import { attempt, hostOf, setPanel, setView } from "../app-state";
import { type SessionsChanged_Serialize as SessionsChanged, commands, events } from "../bindings";

const [sessions, setSessions] = createSignal<SessionsChanged | undefined>(undefined);
/** `charts`, or the session whose summary it is. */
const [openedScores, openScores] = createSignal<"charts" | number | undefined>(undefined);
/** The question before the evening ends. */
const [asksEnd, askEnd] = createSignal(false);
export { askEnd, asksEnd, openScores, openedScores, sessions };

export async function startSessions() {
  const show = (next: SessionsChanged | null) => {
    if (next) setSessions(next);
    flush();
  };
  await events.sessionsChanged.listen(({ payload }) => show(payload as SessionsChanged));
  // Here or on a phone: its summary is on the TV until somebody closes it (docs/ui, rule 19)
  await events.eveningEnded.listen(({ payload }) => {
    askEnd(false);
    setPanel(undefined);
    setView("sing");
    openScores(payload);
    flush();
  });
  show(((await attempt(commands.sessions())) ?? null) as SessionsChanged | null);
}

export const sessionsHost = hostOf<SessionsHost>({
  setSingerName: commands.setSingerName,
  summaryOf: commands.sessionSummary,
  scoreLines: commands.scoreLines,
});
