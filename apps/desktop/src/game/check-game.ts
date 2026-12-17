/** For the checks that sing: what the game view did. */
import { round, summary } from "../check-tools";
import { shownGame } from "./game";

export interface GameReport {
  readonly frames: number;
  readonly fps: number;
  readonly frameMs: ReturnType<typeof summary>;
  readonly drawMs: ReturnType<typeof summary>;
}

/** Of the last seconds. null: the game is not on the window. */
export function gameReport(seconds: number): GameReport | null {
  if (!shownGame) return null;
  const now = performance.now();
  const frames = shownGame.frames.filter(({ at }) => at > now - seconds * 1000);
  const gaps = frames.slice(1).map(({ at }, i) => at - frames[i]!.at);
  return {
    frames: frames.length, frameMs: summary(gaps), drawMs: summary(frames.map(({ cost }) => cost)),
    fps: round(((frames.length - 1) * 1000) / ((frames.at(-1)?.at ?? 0) - (frames[0]?.at ?? 0) || 1)),
  };
}

/** "Player 1: 8000 of 10000", as the score screen has them. */
export const scores = () =>
  (shownGame?.screen.score?.rows ?? []).map(({ name, score, possibleScore }) => `${name}: ${score} of ${possibleScore}`);
