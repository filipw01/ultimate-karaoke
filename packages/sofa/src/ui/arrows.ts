/** Arrows on a page of the TV: from one control to the nearest one that way. */

const STEPS: Readonly<Record<string, readonly [number, number]>> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };

export interface Box { readonly left: number; readonly top: number; readonly right: number; readonly bottom: number }

/** The index of the box that is nearest in that direction, -1 for none. One that is straight ahead comes before one that is only near. */
export function nearest(from: Box, boxes: readonly Box[], key: string): number {
  const step = STEPS[key];
  if (!step) return -1;
  const [x, y] = step;
  const middle = (box: Box) => (x ? box.top + box.bottom : box.left + box.right) / 2;
  let found = -1;
  let least = Infinity;
  boxes.forEach((box, i) => {
    const along = x > 0 ? box.left - from.right : x ? from.left - box.right : y > 0 ? box.top - from.bottom : from.top - box.bottom;
    if (along < -4) return;
    const across = Math.max(0, x ? Math.max(box.top - from.bottom, from.top - box.bottom) : Math.max(box.left - from.right, from.left - box.right));
    const far = along + across * 4 + Math.abs(middle(box) - middle(from)) * 0.05;
    if (far < least) [found, least] = [i, far];
  });
  return found;
}

/**
 * For `onKeyDown` of a page. What scrolls and has nothing to press in it (`tabindex="0"`) scrolls first. Where nothing lies that way the key is
 * left to whoever is around the page: up from the top leads to the row of places.
 */
export function moveByArrows(event: KeyboardEvent, page: HTMLElement): void {
  const step = STEPS[event.key];
  const at = event.target as HTMLElement;
  if (!step || event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey || at.closest('select, [role=slider], input[type=range]')) return;
  if (step[0] && at.matches('input, textarea')) return;
  if (step[1] && at.matches('[data-scrolls]')) {
    const before = at.scrollTop;
    at.scrollBy({ top: step[1] * at.clientHeight * 0.6 });
    if (at.scrollTop !== before) return event.preventDefault();
  }
  const others = [...page.querySelectorAll<HTMLElement>('button:enabled, input:enabled, select:enabled, a[href], [tabindex="0"]')]
    .filter(one => one !== at && one.offsetParent !== null && !at.contains(one));
  const found = others[nearest(at.getBoundingClientRect(), others.map(one => one.getBoundingClientRect()), event.key)];
  if (!found) return;
  event.preventDefault();
  found.focus();
}
