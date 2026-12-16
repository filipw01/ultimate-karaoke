/** Which key does what. The four rules come from spike S5 (spikes/s5-webview/RESULT.md). */

export type Action =
  | { do: "search" | "preview" | "queue" | "load" | "details" | "favourite" | "gamePlayer" | "shortcuts" | "close" }
  | { do: "move"; by: number }
  | { do: "panel"; number: number };

export type KeyPress = Pick<KeyboardEvent, "key" | "code" | "repeat" | "isComposing" | "keyCode" | "ctrlKey" | "metaKey" | "altKey">;

export type Focus = "page" | "text" | "button";

const LETTERS: Record<string, Action> = {
  q: { do: "queue" },
  l: { do: "load" },
  i: { do: "details" },
  h: { do: "favourite" },
  g: { do: "gamePlayer" },
};

const MOVES: Record<string, number> = { ArrowDown: 1, ArrowUp: -1, PageDown: 15, PageUp: -15, Home: -Infinity, End: Infinity };

export function actionOf(press: KeyPress, focus: Focus): Action | undefined {
  // An input method is at work: the key belongs to it
  if (press.isComposing || press.keyCode === 229) return;
  const move = MOVES[press.key];
  if (press.repeat && move === undefined) return;

  const command = press.ctrlKey || press.metaKey;
  if (command) return !press.altKey && letterOf(press) === "f" ? { do: "search" } : undefined;
  if (press.altKey) return;
  if (press.key === "Escape") return { do: "close" };
  // In a text field all other keys are text; the search field handles its own
  if (focus === "text") return;

  if (move !== undefined) return { do: "move", by: move };
  if (press.key === "Enter") return focus === "button" ? undefined : { do: "preview" };
  if (press.key === "?") return { do: "shortcuts" };
  if (press.key === "/") return { do: "search" };
  const digit = /^[1-7]$/.test(press.key) ? press.key : /^Digit([1-7])$/.exec(press.code)?.[1];
  if (digit) return { do: "panel", number: Number(digit) };
  return LETTERS[letterOf(press)];
}

/** The letter on the key, also where the layout writes Cyrillic, Thai or Korean. */
function letterOf(press: Pick<KeyPress, "key" | "code">): string {
  if (/^[a-z]$/i.test(press.key)) return press.key.toLowerCase();
  return /^Key([A-Z])$/.exec(press.code)?.[1]?.toLowerCase() ?? "";
}
