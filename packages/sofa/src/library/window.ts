/** Which rows a scrolled table needs, for a fixed set of elements that show other rows as it scrolls. */

export const ROW_HEIGHT = 43;
const OVERSCAN = 8;

export const firstRow = (top: number, rowHeight = ROW_HEIGHT) => Math.max(0, Math.floor(top / rowHeight) - OVERSCAN);
export const slotCount = (height: number, rowHeight = ROW_HEIGHT) => Math.ceil(height / rowHeight) + 2 * OVERSCAN + 1;

/** The one row of the window that slot `slot` shows: the same row keeps its slot while it is in the window. */
export const rowOfSlot = (slot: number, first: number, slots: number) => first + ((((slot - first) % slots) + slots) % slots);

/** Where to scroll so that the row can be seen; undefined if it can already. `head` covers the top of the view. */
export function scrollToShow(row: number, top: number, height: number, head: number, rowHeight = ROW_HEIGHT): number | undefined {
  const from = row * rowHeight;
  const to = from + rowHeight;
  if (from < top) return from;
  if (to > top + height - head) return to - height + head;
  return undefined;
}

/** The row after moving `by` from `row` (-1: none is chosen yet), or -1 without rows. */
export function moved(row: number, by: number, count: number): number {
  if (count === 0) return -1;
  if (row < 0 && Number.isFinite(by)) return by > 0 ? 0 : count - 1;
  return Math.min(count - 1, Math.max(0, row + by));
}
