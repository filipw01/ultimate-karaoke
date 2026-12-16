import { commands, type DrawStats } from "./bindings";

export type Summary = { n: number; mean: number; p50: number; p95: number; p99: number; max: number };

export function summary(values: ArrayLike<number>): Summary {
  const s = Float64Array.from(values).sort();
  const at = (q: number) => s[Math.min(s.length - 1, Math.floor(s.length * q))] ?? 0;
  const r = (x: number) => Math.round(x * 1000) / 1000;
  let sum = 0;
  for (const v of s) sum += v;
  return { n: s.length, mean: r(sum / (s.length || 1)), p50: r(at(0.5)), p95: r(at(0.95)), p99: r(at(0.99)), max: r(at(1)) };
}

export type FrameResult = {
  seconds: number;
  fps: number;
  /** Between two animation frames, in ms. */
  frame: Summary;
  /** Frames that came later than 1.5 times 1/60 s (25 ms): a visible hitch at 60 Hz. */
  over25ms: number;
  over34ms: number;
  /** Time spent in our own code per frame, in ms. */
  script: Summary;
  /** What GTK painted meanwhile. */
  painted: { fps: number; interval: Summary; over25ms: number };
  /** Processor and graphics time used per second, in ms, by process. */
  busyMsPerSecond: Record<string, number>;
};

const nextFrame = () => new Promise<number>((r) => requestAnimationFrame(r));
export const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));

/** Calls `step` in every animation frame for `seconds`, and measures. `step` gets the seconds since the start. */
export async function measureFrames(seconds: number, step: (t: number, frame: number) => void): Promise<FrameResult> {
  for (let i = 0; i < 10; i++) await nextFrame();
  const cpuBefore = await commands.cpuTimes();
  await commands.drawStats();
  const gaps: number[] = [];
  const costs: number[] = [];
  const start = performance.now();
  let last = 0;
  let frame = 0;
  await new Promise<void>((done) => {
    const tick = () => {
      const now = performance.now();
      if (last) gaps.push(now - last);
      last = now;
      if (now - start >= seconds * 1000) return done();
      step((now - start) / 1000, frame++);
      costs.push(performance.now() - now);
      requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  });
  const took = (performance.now() - start) / 1000;
  const drawn: DrawStats = await commands.drawStats();
  const cpuAfter = await commands.cpuTimes();
  const late = (list: number[], ms: number) => list.filter((g) => g > ms).length;
  return {
    seconds: took,
    fps: gaps.length / took,
    frame: summary(gaps),
    over25ms: late(gaps, 25),
    over34ms: late(gaps, 34),
    script: summary(costs),
    painted: { fps: drawn.count / took, interval: summary(drawn.intervalsMs), over25ms: late(drawn.intervalsMs, 25) },
    busyMsPerSecond: Object.fromEntries(
      Object.entries(cpuAfter).map(([k, v]) => [k, Math.round((v - (cpuBefore[k] ?? 0)) / took)]),
    ),
  };
}

export async function environment() {
  return {
    ...(await commands.environment()),
    userAgent: navigator.userAgent,
    devicePixelRatio,
    inner: [innerWidth, innerHeight],
    crossOriginIsolated,
    visibility: document.visibilityState,
    cores: navigator.hardwareConcurrency,
  };
}
