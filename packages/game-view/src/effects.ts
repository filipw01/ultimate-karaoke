/** Everything that moves by itself, as functions of time. After UltraStar Deluxe, with Ultrastar DJ's numbers. */

const lerp = (from: number, to: number, share: number): number => from + (to - from) * share;
const clamp01 = (value: number): number => Math.min(1, Math.max(0, value));

const TWINKLE_SEC = 0.53;

/** 0 to 1 and back, for ever. `phase` in twinkles. */
export const twinkle = (sec: number, phase: number): number => (1 - Math.cos(2 * Math.PI * (sec / TWINKLE_SEC + phase))) / 2;

/** A number from 0 to 1 that looks random and is always the same: stars must not jump between frames. */
export function scatter(index: number): number {
  let h = Math.imul(index, 2654435761) >>> 0;
  h = Math.imul(h ^ (h >>> 15), 2246822519) >>> 0;
  h = (h ^ (h >>> 13)) >>> 0;
  return (h & 0xffff) / 65535;
}

/** A border's opacity with its glow. */
export interface Flare { readonly border: number; readonly glow: number; readonly blur: number }
interface FlareCurve { readonly start: Flare; readonly peak: Flare; readonly settled: Flare }

export const FLARE_SEC = 0.5;
const PEAK_SHARE = 0.4;

export const FLARES = {
  normal: { start: { border: 0.6, glow: 0, blur: 0 }, peak: { border: 1, glow: 0.5, blur: 10 }, settled: { border: 0.7, glow: 0.25, blur: 6 } },
  golden: { start: { border: 0.6, glow: 0, blur: 0 }, peak: { border: 1, glow: 0.75, blur: 14 }, settled: { border: 0.9, glow: 0.4, blur: 8 } },
  rap: { start: { border: 0.5, glow: 0, blur: 0 }, peak: { border: 1, glow: 0.85, blur: 18 }, settled: { border: 0.8, glow: 0.35, blur: 6 } },
} satisfies Record<string, FlareCurve>;

/** `share`: 0 at the hit, 1 when settled. */
export function flareAt(curve: FlareCurve, share: number): Flare {
  const [from, to, part] = share < PEAK_SHARE
    ? [curve.start, curve.peak, share / PEAK_SHARE] : [curve.peak, curve.settled, (share - PEAK_SHARE) / (1 - PEAK_SHARE)];
  return { border: lerp(from.border, to.border, part), glow: lerp(from.glow, to.glow, part), blur: lerp(from.blur, to.blur, part) };
}

export const flareShare = (sinceSec: number): number => clamp01(sinceSec / FLARE_SEC);

/** Golden notes shimmer. */
export const shimmer = (sec: number): number => 0.875 + 0.125 * Math.sin((2 * Math.PI * sec) / 1.4);

const POP_SEC = 0.35;
const RISE_SEC = 0.55;
const FADE_SEC = 0.2;

/** The word after a phrase: pops up, rises, fades. `null`: not to be seen. `rise` is a share of the way. */
export function ratingAt(sinceSec: number): { scale: number; rise: number; alpha: number } | null {
  if (!(sinceSec >= 0 && sinceSec < POP_SEC + RISE_SEC + FADE_SEC)) return null;
  if (sinceSec < POP_SEC) return { scale: Math.sin((sinceSec / POP_SEC) * (Math.PI / 2)), rise: 0, alpha: 1 };
  const rising = (sinceSec - POP_SEC) / RISE_SEC;
  if (rising < 1) return { scale: 1, rise: rising ** 2, alpha: 1 - 0.3 * rising };
  return { scale: 1, rise: 1, alpha: 0.7 * (1 - (sinceSec - POP_SEC - RISE_SEC) / FADE_SEC) };
}

/** A star that flies: where it starts (shares of the lane), pixels per second, seconds, pixels. */
interface Spark { x: number; y: number; vx: number; vy: number; delay: number; life: number; size: number }

const BURST_SEC = 0.7;
const BURST: readonly Spark[] = Array.from({ length: 48 }, (_, i) => {
  const random = (n: number) => scatter(i * 7 + n + 1);
  const angle = random(0) * 2 * Math.PI;
  const speed = 60 + random(1) * 150;
  return {
    x: 0.05 + random(2) * 0.9, y: 0.15 + random(3) * 0.7, vx: Math.cos(angle) * speed, vy: Math.sin(angle) * speed,
    delay: random(4) * 0.15, life: 0.27 + random(5) * 0.27, size: 5 + random(6) * 6,
  };
});

/** Draws one star: its middle, radius and opacity. */
export type PutStar = (x: number, y: number, radius: number, alpha: number) => void;
interface Box { readonly x: number; readonly y: number; readonly width: number; readonly height: number }

/** A full phrase. */
export function burst(lane: Box, sinceSec: number, put: PutStar): void {
  if (!(sinceSec >= 0 && sinceSec < BURST_SEC)) return;
  for (const s of BURST) {
    const t = sinceSec - s.delay;
    if (t >= 0 && t < s.life) put(lane.x + s.x * lane.width + s.vx * t, lane.y + s.y * lane.height + s.vy * t, s.size, 1 - t / s.life);
  }
}

const NOTE_STARS = [{ dx: -4, dy: -2, scale: 1, phase: 0 }, { dx: -15, dy: 3, scale: 0.7, phase: 0.35 }, { dx: 2, dy: 7, scale: 0.55, phase: 0.7 }];
const BADGE_WIDTH = 20;

/** Three stars at the top right corner of a perfect note, left of its badge. */
export function noteStars(bar: Box, sec: number, seed: number, hasBadge: boolean, put: PutStar): void {
  const size = Math.min(14, Math.max(6, bar.height * 0.35));
  const right = bar.x + bar.width - (hasBadge ? BADGE_WIDTH : 0);
  for (const s of NOTE_STARS) put(right + s.dx, bar.y + s.dy, size * s.scale, twinkle(sec, s.phase + seed * 0.13));
}

/** On the sung part of a golden note, about one star every 12 pixels. */
export function goldenSparkles(bar: Box, fromX: number, toX: number, sec: number, seed: number, put: PutStar): void {
  const count = Math.floor((toX - fromX) / 12) + 1;
  const size = Math.min(10, Math.max(4, bar.height * 0.22));
  for (let k = 0; k < count; k++) {
    const random = scatter(seed * 31 + k);
    put(fromX + ((k + 0.5) * (toX - fromX)) / count, bar.y + bar.height * (0.15 + 0.7 * scatter(seed * 17 + k * 7 + 3)),
      size * (0.6 + 0.4 * random), twinkle(sec, random));
  }
}

/** The edge of the fill while a golden note is hit. */
export const tipAlpha = (sec: number): number => 0.6 + 0.4 * Math.abs(Math.sin(sec * 23));
export const tipRadius = (barHeight: number): number => Math.min(10, Math.max(4, barHeight * 0.22)) * 1.5;

export const SHOWER_SEC = 5;

/** The winner's stars on the score screen. */
export function starShower(width: number, height: number, sinceSec: number, put: PutStar): void {
  if (!(sinceSec >= 0 && sinceSec < SHOWER_SEC)) return;
  const fade = Math.min(1, sinceSec / 0.8, SHOWER_SEC - sinceSec);
  const size = Math.min(16, Math.max(6, height * 0.012));
  for (let i = 0; i < 60; i++) {
    const drift = 18 * (0.5 + scatter(i * 5 + 2)) * sinceSec;
    const y = (((scatter(i * 7 + 3) * height - drift) % height) + height) % height;
    const alpha = fade * twinkle(sinceSec * (0.6 + 0.6 * scatter(i * 13 + 5)), scatter(i * 17 + 6));
    put(scatter(i * 3 + 1) * width, y, size * (0.5 + scatter(i * 11 + 4)), alpha);
  }
}

// ──── Mic meter ────

export const METER_BARS = 5;
const FALL_PER_SEC = 2.5;
/** Each bar at its own pace, so the meter looks alive. */
const WOBBLE = [[9.1, 0], [12.7, 1.3], [7.9, 2.1], [11.3, 0.7], [8.6, 2.8]] as const;

/** Moves the bars on: up at once, down slowly. */
export function moveMeter(bars: number[], level: number, sec: number, passedSec: number): void {
  WOBBLE.forEach(([speed, phase], i) => {
    const target = level * (0.55 + 0.45 * (0.5 + 0.5 * Math.sin(sec * speed + phase)));
    bars[i] = Math.max(target, (bars[i] ?? 0) - FALL_PER_SEC * Math.min(0.1, Math.max(0, passedSec)));
  });
}
