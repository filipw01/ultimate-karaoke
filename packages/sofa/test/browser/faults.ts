/**
 * What of a page lies over something else, is cut off or leaves its box. It uses nothing from outside itself: a test hands it to the browser as
 * text. What a list hides because it scrolls is no fault; what it cuts at a side is.
 */
export function faults(selector: string): string[] {
  interface Part { readonly name: string; readonly of: Element; left: number; right: number; top: number; bottom: number }
  const found = new Set<string>();
  const parts: Part[] = [];
  const root = document.querySelector(selector);
  if (!root) return [`there is no ${selector}`];
  // A list has a little more than the page, for the rings around what is in focus
  const spare = parseFloat(getComputedStyle(root).fontSize) * 0.4;
  const page = root.getBoundingClientRect();
  const add = (of: Element, name: string, box: DOMRect, air: number) => {
    const part: Part = { name, of, left: box.left, right: box.right, top: box.top + box.height * air, bottom: box.bottom - box.height * air };
    for (let up: Element | null = of; up && up !== root.parentElement; up = up.parentElement) {
      const style = getComputedStyle(up);
      if (style.overflowX === 'visible' && style.overflowY === 'visible') continue;
      const edge = up.getBoundingClientRect();
      if (part.bottom <= edge.top + 1 || part.top >= edge.bottom - 1) return;
      if (style.overflowY === 'hidden' && (part.top < edge.top - 2 || part.bottom > edge.bottom + 2)) found.add(`${name} is cut off`);
      if (style.textOverflow === 'ellipsis' ? edge.width < 40 && part.right > edge.right + 1 : part.left < edge.left - 1 || part.right > edge.right + 1) found.add(`${name} is cut off at a side`);
      part.left = Math.max(part.left, edge.left);
      part.right = Math.min(part.right, edge.right);
      part.top = Math.max(part.top, edge.top);
      part.bottom = Math.min(part.bottom, edge.bottom);
    }
    if (part.left < page.left - spare || part.right > page.right + spare || part.top < page.top - spare || part.bottom > page.bottom + spare) found.add(`${name} leaves the page`);
    parts.push(part);
  };
  for (const of of root.querySelectorAll('*')) {
    if (!of.getClientRects().length || getComputedStyle(of).visibility === 'hidden') continue;
    if (of.matches('button, input, select, canvas')) add(of, `${of.tagName.toLowerCase()} ${(of.getAttribute('aria-label') || of.textContent || '').trim().slice(0, 40)}`, of.getBoundingClientRect(), 0);
    for (const text of of.childNodes) {
      if (text.nodeType !== Node.TEXT_NODE || !text.textContent!.trim()) continue;
      const range = document.createRange();
      range.selectNodeContents(text);
      for (const line of range.getClientRects()) if (line.width > 1) add(of, `"${text.textContent!.trim().slice(0, 40)}"`, line, 0.18);
    }
  }
  parts.forEach((a, i) => {
    for (const b of parts.slice(i + 1)) {
      if (a.of.contains(b.of) || b.of.contains(a.of)) continue;
      const [x, y] = [Math.min(a.right, b.right) - Math.max(a.left, b.left), Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top)];
      if (x > 1 && y > 1) found.add(`${a.name} and ${b.name} overlap by ${Math.round(x)} × ${Math.round(y)}`);
    }
  });
  if (parts.length < 3) found.add(`only ${parts.length} things on the page`);
  return [...found];
}
