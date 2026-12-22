/**
 * What of the TV lies over something else, or is not all on the screen. Texts count by their lines, without the
 * air above and below the letters; a text that ends in "…" by what is left of it. It uses nothing from outside itself: `test/browser/tv-fits.test.ts` hands it to a page as text.
 */
export function faults(): string[] {
  type Part = { name: string; of: Element; left: number; right: number; top: number; bottom: number };
  const parts: Part[] = [];
  const found = new Set<string>();
  const roots = [...document.querySelectorAll(".tv, .row-button")];
  const cut = (of: Element, box: DOMRect, air: number) => {
    let [left, right, top, bottom] = [box.left, box.right, box.top + box.height * air, box.bottom - box.height * air];
    for (let up = of; up && !up.matches(".tv"); up = up.parentElement!) {
      if (getComputedStyle(up).textOverflow !== "ellipsis") continue;
      const edge = up.getBoundingClientRect();
      [left, right] = [Math.max(left, edge.left), Math.min(right, edge.right)];
    }
    return { left, right, top, bottom };
  };
  for (const root of roots) {
    for (const of of [root, ...root.querySelectorAll("*")]) {
      if (getComputedStyle(of).visibility === "hidden" || !of.getClientRects().length) continue;
      if (of.matches("button, canvas, .tv-chip, .tv-mic, .tv-singer, .tv-start-pill, [role=switch]")) {
        parts.push({ name: `${of.tagName.toLowerCase()} ${(of.textContent || of.getAttribute("aria-label") || "").trim().slice(0, 40)}`, of, ...cut(of, of.getBoundingClientRect(), 0) });
      }
      for (const text of of.childNodes) {
        if (text.nodeType !== Node.TEXT_NODE || !text.textContent!.trim()) continue;
        const range = document.createRange();
        range.selectNodeContents(text);
        for (const line of range.getClientRects()) if (line.width > 1) parts.push({ name: `"${text.textContent!.trim().slice(0, 40)}"`, of, ...cut(of, line, 0.18) });
        // After an "…" a text may be gone, but not all of it
        if (getComputedStyle(of).textOverflow === "ellipsis" && of.getBoundingClientRect().width < 40) found.add(`${of.className} is squeezed to nothing`);
      }
    }
  }
  for (const [i, a] of parts.entries()) {
    if (a.right - a.left < 1) continue;
    if (a.left < -1 || a.top < -1 || a.right > innerWidth + 1 || a.bottom > innerHeight + 1) found.add(`${a.name} leaves the screen`);
    for (const b of parts.slice(i + 1)) {
      if (a.of.contains(b.of) || b.of.contains(a.of)) continue;
      const [x, y] = [Math.min(a.right, b.right) - Math.max(a.left, b.left), Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top)];
      if (x > 1 && y > 1) found.add(`${a.name} and ${b.name} overlap by ${Math.round(x)} × ${Math.round(y)}`);
    }
  }
  if (parts.length < 6) found.add(`only ${parts.length} things on the TV`);
  if (document.querySelector(".toast")) found.add(`a notice: ${document.querySelector(".toast")!.textContent}`);
  return [...found];
}
