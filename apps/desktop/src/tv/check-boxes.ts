/**
 * What of the shell and its page lies over something else, is cut off, or is not all on the screen. Texts count by their
 * lines, without the air above and below the letters; a text that ends in "…" by what is left of it, and what a list has
 * scrolled away not at all. `root`: what it looks at, such as an open window in place of the shell. It uses nothing from outside itself: `test/browser/tv-fits.test.ts` hands it to a page as text.
 */
export function faults(root = ".shell"): string[] {
  type Part = { name: string; of: Element; left: number; right: number; top: number; bottom: number };
  const parts: Part[] = [];
  const found = new Set<string>();
  const add = (name: string, of: Element, box: DOMRect, air: number) => {
    const part = { name, of, left: box.left, right: box.right, top: box.top + box.height * air, bottom: box.bottom - box.height * air };
    for (let up: Element | null = of; up && !up.matches(root); up = up.parentElement) {
      const { overflowX, overflowY, textOverflow, webkitLineClamp } = getComputedStyle(up);
      if (overflowX === "visible" && overflowY === "visible") continue;
      const edge = up.getBoundingClientRect();
      const [x, y] = [Math.max(edge.left - part.left, part.right - edge.right), Math.max(edge.top - part.top, part.bottom - edge.bottom)];
      const mayEnd = textOverflow === "ellipsis" || webkitLineClamp !== "none";
      if ((x > 2 && overflowX === "hidden" && !mayEnd) || (y > 2 && overflowY === "hidden" && !mayEnd)) found.add(`${name} is cut off`);
      [part.left, part.right] = [Math.max(part.left, edge.left), Math.min(part.right, edge.right)];
      [part.top, part.bottom] = [Math.max(part.top, edge.top), Math.min(part.bottom, edge.bottom)];
    }
    if (part.right - part.left >= 1 && part.bottom - part.top >= 1) parts.push(part);
  };
  for (const of of document.querySelectorAll(`${root} *`)) {
    if (getComputedStyle(of).visibility === "hidden" || !of.getClientRects().length) continue;
    if (of.matches("button, input, canvas, img, .tv-chip, .tv-mic, .tv-singer, .tv-cover, [role=switch], [role=slider], [data-box]")) {
      const what = of.textContent || of.getAttribute("aria-label") || of.getAttribute("placeholder") || "";
      add(`${of.tagName.toLowerCase()} ${what.trim().slice(0, 40)}`, of, of.getBoundingClientRect(), 0);
    }
    for (const text of of.childNodes) {
      if (text.nodeType !== Node.TEXT_NODE || !text.textContent!.trim()) continue;
      const range = document.createRange();
      range.selectNodeContents(text);
      for (const line of range.getClientRects()) if (line.width > 1) add(`"${text.textContent!.trim().slice(0, 40)}"`, of, line, 0.18);
      // After an "…" a text may be gone, but not all of it
      if (getComputedStyle(of).textOverflow === "ellipsis" && of.getBoundingClientRect().width < 40 && of.scrollWidth > of.clientWidth + 1) found.add(`${of.className} is squeezed to nothing`);
    }
  }
  for (const [i, a] of parts.entries()) {
    if (a.left < -1 || a.top < -1 || a.right > innerWidth + 1 || a.bottom > innerHeight + 1) found.add(`${a.name} leaves the screen`);
    for (const b of parts.slice(i + 1)) {
      if (a.of.contains(b.of) || b.of.contains(a.of)) continue;
      const [x, y] = [Math.min(a.right, b.right) - Math.max(a.left, b.left), Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top)];
      if (x > 1 && y > 1) found.add(`${a.name} and ${b.name} overlap by ${Math.round(x)} × ${Math.round(y)}`);
    }
  }
  if (parts.length < 6) found.add(`only ${parts.length} things in the window`);
  if (document.querySelector(".toast")) found.add(`a notice: ${document.querySelector(".toast")!.textContent}`);
  return [...found];
}
