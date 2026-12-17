/** The singing sessions, and whose summary or which charts are open over the window. */
import type { SessionsHost } from "@uk/dj-panels";
import { createSignal, flush } from "solid-js";
import { attempt, hostOf } from "../app-state";
import { type SessionsChanged_Serialize as SessionsChanged, commands, events } from "../bindings";

const [sessions, setSessions] = createSignal<SessionsChanged | undefined>(undefined);
/** `charts`, or the session whose summary it is. */
const [openedScores, openScores] = createSignal<"charts" | number | undefined>(undefined);
export { openScores, openedScores, sessions };

export async function startSessions() {
  const show = (next: SessionsChanged | null) => {
    if (next) setSessions(next);
    flush();
  };
  await events.sessionsChanged.listen(({ payload }) => show(payload as SessionsChanged));
  show(((await attempt(commands.sessions())) ?? null) as SessionsChanged | null);
}

export const sessionsHost = hostOf<SessionsHost>({
  startSession: commands.startSession,
  endSession: commands.endSession,
  setSingerName: commands.setSingerName,
  summaryOf: commands.sessionSummary,
  scoreLines: commands.scoreLines,
});
