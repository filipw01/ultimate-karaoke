/** Typing in an open list jumps to an entry, as in the system's own lists. */

/** Letters that follow each other within this time are one word. */
const PAUSE_MS = 1000;
let word = '';
let last = 0;
let where: unknown;

const plain = (text: string) => text.trim().toLowerCase().normalize('NFD').replaceAll(/\p{M}/gu, '').replaceAll('ł', 'l');

/** The entry that begins with what was typed, from `at` on and around, -1 for none. One letter, or the same again, goes on to the next. Accents do not matter. */
export function typedEntry(labels: readonly string[], at: number, typed: string): number {
  const letters = [...plain(typed)];
  if (!letters.length) return -1;
  const isOne = letters.every(letter => letter === letters[0]);
  const start = isOne ? letters[0]! : letters.join('');
  const from = Math.max(0, isOne ? at + 1 : at);
  for (let i = 0; i < labels.length; i++) {
    const index = (from + i) % labels.length;
    if (plain(labels[index]!).startsWith(start)) return index;
  }
  return -1;
}

/** For `onKeyDown` of an open list with the focus on one of `items`. True: the key was a letter for it. A space belongs to a word that was begun, else it chooses. */
export function jumpByTyping(event: KeyboardEvent & { currentTarget: HTMLElement }, items: readonly HTMLElement[]): boolean {
  // Option on a Mac and AltGr (Ctrl with Alt) write letters
  if (event.key.length !== 1 || event.isComposing || ((event.ctrlKey || event.metaKey) && !event.altKey)) return false;
  if (where !== event.currentTarget || event.timeStamp - last > PAUSE_MS) word = '';
  if (event.key === ' ' && !word) return false;
  where = event.currentTarget;
  last = event.timeStamp;
  word += event.key;
  const found = items[typedEntry(items.map(item => item.textContent), items.indexOf(document.activeElement as HTMLElement), word)];
  found?.focus();
  found?.scrollIntoView({ block: 'nearest' });
  return true;
}
