/** What the Songbook panel says and how large its code is. */

/** Below are the system's. null: no port. */
export function portOf(text: string): number | null {
  const port = /^\s*\d+\s*$/.test(text) ? Number(text) : NaN;
  return port >= 1024 && port <= 65535 ? port : null;
}

/** The side of one square of the code in CSS pixels. It is a whole number of the screen's: with blurred edges phones cannot read it. */
export const squareSize = (count: number, room: number, pixelRatio: number): number => Math.max(1, Math.floor((room * pixelRatio) / count)) / pixelRatio;
