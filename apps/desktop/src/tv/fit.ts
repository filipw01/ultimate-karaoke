/** What the TV says fits above its foot, however much it is: its type gets smaller until it does. */
import { onCleanup } from "solid-js";

/** Of the TV's own size. Smaller could not be read from the sofa. */
const SMALLEST = 0.4;

/** `ref` of a grid with one row: it has the height that is there, its columns the height they need. */
export function fitted(section: HTMLElement) {
  const fits = () => {
    const style = getComputedStyle(section);
    const room = section.clientHeight - parseFloat(style.paddingTop) - parseFloat(style.paddingBottom);
    return [...section.children].every((column) => getComputedStyle(column).position === "absolute" || (column as HTMLElement).offsetHeight <= room + 1);
  };
  const fit = () => {
    let size = 1;
    section.style.fontSize = "";
    while (!fits() && size > SMALLEST) {
      size -= 0.04;
      section.style.fontSize = `${size}em`;
    }
  };
  // The window, the texts, the fonts
  const sizes = new ResizeObserver(fit);
  const content = new MutationObserver(() => {
    watch();
    fit();
  });
  const watch = () => {
    sizes.disconnect();
    for (const element of [section, ...section.children]) sizes.observe(element);
  };
  content.observe(section, { childList: true, subtree: true, characterData: true });
  watch();
  onCleanup(() => {
    sizes.disconnect();
    content.disconnect();
  });
}
