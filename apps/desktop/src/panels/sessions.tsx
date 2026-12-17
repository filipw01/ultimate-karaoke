import { ScoreCharts, SessionSummary, Sessions, TITLES } from "@uk/dj-panels";
import { Show } from "solid-js";
import { page } from "../app-state";
import { openScores, openedScores, sessions, sessionsHost } from "../party/sessions";
import { noSound } from "../sound/audio";
import { t } from "../texts";
import { Panel } from "./panel";

export function SessionsPanel() {
  return (
    <Panel title={t(TITLES.sessions)}>
      <Show when={sessions()} fallback={<p class="muted">{noSound()}</p>}>
        {(view) => <Sessions page={page} view={view()} host={sessionsHost} window={{ openSummary: openScores, openCharts: () => openScores("charts") }} />}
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
