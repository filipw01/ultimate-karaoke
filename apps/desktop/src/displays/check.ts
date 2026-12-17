/**
 * `--check-part displays`: the windows of the displays, as far as they go without a song. Needs three screens, and a settings
 * folder in which both displays were fullscreen on the second and the third (tools/displays-check.sh).
 */
import { emit, listen } from "@tauri-apps/api/event";
import { type DisplayId, type DisplaysView, commands } from "../bindings";
import { expect, picture, round, sleep, summary, until } from "../check-tools";
import type { Game } from "./game";
import { displays } from "./state";

/** What a display's page says about itself when it is asked. */
interface PageReport {
  readonly window: string;
  readonly size: string;
  readonly frames: number;
  readonly fps: number;
  readonly frameMs: ReturnType<typeof summary>;
  readonly drawMs: ReturnType<typeof summary>;
  readonly clicks: number;
  /** "Player 1: 8000 of 10000". */
  readonly scores: readonly string[];
}

const ASK = "check-displays";
const ANSWER = "check-display";

/** In a display's page. */
export function answerChecks(window: string, game: Game) {
  let clicks = 0;
  addEventListener("click", () => clicks++);
  void listen<number>(ASK, ({ payload: seconds }) => {
    const now = performance.now();
    const frames = game.frames.filter(({ at }) => at > now - seconds * 1000);
    const gaps = frames.slice(1).map(({ at }, i) => at - frames[i]!.at);
    const report: PageReport = {
      window, size: `${innerWidth}×${innerHeight}`, frames: frames.length, clicks,
      fps: round(((frames.length - 1) * 1000) / ((frames.at(-1)?.at ?? 0) - (frames[0]?.at ?? 0) || 1)),
      frameMs: summary(gaps), drawMs: summary(frames.map(({ cost }) => cost)),
      scores: (game.screen.score?.rows ?? []).map(({ name, score, possibleScore }) => `${name}: ${score} of ${possibleScore}`),
    };
    void emit(ANSWER, report);
  });
}

/** Of the last seconds, from every display's page. */
export async function askDisplays(seconds: number): Promise<PageReport[]> {
  const reports: PageReport[] = [];
  const stop = await listen<PageReport>(ANSWER, ({ payload }) => void reports.push(payload));
  await emit(ASK, seconds);
  await sleep(500);
  stop();
  return reports.toSorted((a, b) => a.window.localeCompare(b.window));
}

const of = (id: DisplayId): DisplaysView["displays"][number] | undefined => displays()?.displays.find((display) => display.id === id);

export async function displaysSteps(report: Record<string, unknown>) {
  await until("the displays are known", () => displays() !== undefined);
  report.atStart = displays();
  expect("three screens", displays()?.screenCount === 3);
  expect("no single-screen mode with them", displays()?.isSingleScreen === false);

  await commands.openDisplay("Beamer1");
  await commands.openDisplay("Beamer2");
  await until("both displays are fullscreen where they were", () => !!of("Beamer1")?.isFullscreen && !!of("Beamer2")?.isFullscreen);
  await sleep(1500);
  report.open = displays();
  report.pages = await askDisplays(5);
  // For the pictures from outside
  await commands.checkReport("step-fullscreen", "{}");
  await sleep(2500);
  // One, if the tool has something to click with
  report.clicks = (await askDisplays(1)).map(({ window, clicks }) => `${window}: ${clicks}`);

  await commands.setDisplayFullscreen("Beamer1", false);
  await until("out of fullscreen", () => of("Beamer1")?.isFullscreen === false);
  await sleep(1000);
  report.windowed = displays();
  await commands.checkReport("step-windowed", "{}");
  await sleep(2500);
  await commands.setDisplayFullscreen("Beamer1", true);
  await until("and in again", () => of("Beamer1")?.isFullscreen === true);

  await commands.assignPlayer(1, "Beamer1");
  await commands.assignPlayer(1, "Beamer2");
  await until("a player is on one display", () => of("Beamer1")?.playerIds.length === 0 && of("Beamer2")?.playerIds[0] === 1);

  // The script takes the second screen away for a while now
  await commands.checkReport("step-unplug", "{}");
  await until("two screens", () => displays()?.screenCount === 2, 15_000);
  await until("the display without a screen left fullscreen", () => of("Beamer1")?.isFullscreen === false);
  await sleep(1500);
  report.unplugged = displays();
  expect("the other one stays", of("Beamer2")?.isFullscreen === true);
  await picture("displays-unplugged");
  await commands.checkReport("step-plug", "{}");
  await until("three screens again", () => displays()?.screenCount === 3, 15_000);
  await until("it is back, fullscreen", () => of("Beamer1")?.isFullscreen === true);
  await sleep(1500);
  report.back = displays();
  await commands.checkReport("step-back", "{}");
  await sleep(2000);

  await commands.setSingleScreenMode("On");
  await until("single-screen mode closes them", () => !of("Beamer1")?.isOpen && !of("Beamer2")?.isOpen && !!displays()?.isSingleScreen);
  await commands.setSingleScreenMode("Automatic");
  await until("and goes again", () => displays()?.isSingleScreen === false);
  await commands.openDisplay("Beamer2");
  await until("a display opens again", () => !!of("Beamer2")?.isFullscreen);
  report.video = await commands.videoStats();
  // The app closes with a display open: nothing may be left
}
