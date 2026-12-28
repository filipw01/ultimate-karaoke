/** What the TV says fits above its foot, however much it is: its type gets smaller until it does. */
import { onCleanup } from "solid-js";

/** Of the TV's own size. Smaller could not be read from the sofa. */
const SMALLEST = 0.4;

/** `ref` of a grid with one row: it has the height that is there, its columns the height they need. */
export function fitted(section: HTMLElement) {
  const fits = () => {
    const style = getComputedStyle(section);
    const room = section.clientHeight - parseFloat(style.paddingTop) - parseFloat(style.paddingBottom);
    const isHigh = [...section.children].every(
      (column) => ["absolute", "fixed"].includes(getComputedStyle(column).position) || (column as HTMLElement).offsetHeight <= room + 1,
    );
    // Rows below one another are higher together than each
    return isHigh && section.scrollHeight <= section.clientHeight + 1;
  };
  /** The next song's title gives way first: on one line if a little smaller does it, else on two, and smaller still. */
  const fitTitle = () => {
    const title = section.querySelector<HTMLElement>(".tv-title");
    if (!title) return;
    title.style.fontSize = "";
    const lines = () => Math.round(title.offsetHeight / parseFloat(getComputedStyle(title).lineHeight));
    const full = parseFloat(getComputedStyle(title).fontSize) / parseFloat(getComputedStyle(title.parentElement!).fontSize);
    let size = full;
    const set = (to: number) => (title.style.fontSize = `${(size = to)}em`);
    while (lines() > 1 && size > full * 0.76) set(size - 0.2);
    if (lines() > 2) set(full * 0.67);
    while (!fits() && size > full * 0.6) set(size - 0.2);
  };
  const fit = () => {
    let size = 1;
    section.style.fontSize = "";
    fitTitle();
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
