/** Which key does what. The four rules come from spike S5 (spikes/s5-webview/RESULT.md). */

export type Action =
  | { do: "search" | "preview" | "queue" | "load" | "details" | "favourite" | "gamePlayer" | "shortcuts" | "close" }
  | { do: "play" | "stop" | "home" | "getReady" | "skipForward" | "skipToLyrics" }
  | { do: "previewPlay" | "previewQueue" | "previewLoad" }
  | { do: "volume"; of: "Game" | "Preview"; up: boolean }
  | { do: "move"; by: number }
  | { do: "panel"; number: number };

export type KeyPress = Pick<KeyboardEvent, "key" | "code" | "repeat" | "isComposing" | "keyCode" | "ctrlKey" | "metaKey" | "altKey" | "shiftKey">;

export type Focus = "page" | "text" | "button";

const LETTERS: Record<string, Action> = {
  q: { do: "queue" },
  l: { do: "load" },
  i: { do: "details" },
  h: { do: "favourite" },
  g: { do: "gamePlayer" },
};

/** With Ctrl or ⌘, also while typing: nothing starts or stops the game by accident. */
const GAME: Record<string, Action> = {
  f: { do: "search" },
  p: { do: "play" },
  e: { do: "stop" },
  s: { do: "home" },
  g: { do: "getReady" },
};

/** With Shift: the song in the preview. */
const PREVIEW: Record<string, Action> = { q: { do: "previewQueue" }, l: { do: "previewLoad" } };

const DIGIT = /^[1-7]$/;
const MOVES: Record<string, number> = { ArrowDown: 1, ArrowUp: -1, PageDown: 15, PageUp: -15, Home: -Infinity, End: Infinity };

export function actionOf(press: KeyPress, focus: Focus): Action | undefined {
  // An input method is at work: the key belongs to it
  if (press.isComposing || press.keyCode === 229) return;
  const move = MOVES[press.key];
  if (press.repeat && move === undefined) return;
  const upOrDown = press.key === "ArrowUp" || press.key === "ArrowDown";
  const volume = (of: "Game" | "Preview"): Action => ({ do: "volume", of, up: press.key === "ArrowUp" });

  const command = press.ctrlKey || press.metaKey;
  if (command) {
    if (press.altKey) return;
    if (upOrDown) return volume("Game");
    // Not while typing: there it moves the cursor, and a skip cannot be undone
    if (press.key === "ArrowRight") return focus === "text" ? undefined : { do: press.shiftKey ? "skipToLyrics" : "skipForward" };
    return press.shiftKey ? undefined : GAME[letterOf(press)];
  }
  if (press.altKey) return;
  if (press.key === "Escape") return { do: "close" };
  // In a text field all other keys are text; the search field handles its own
  if (focus === "text") return;

  // By the character: many layouts write "?" and "/" with Shift
  if (press.key === "?") return { do: "shortcuts" };
  if (press.key === "/") return { do: "search" };
  // A French keyboard writes digits with Shift
  if (press.shiftKey && !DIGIT.test(press.key)) return upOrDown ? volume("Preview") : PREVIEW[letterOf(press)];
  if (move !== undefined) return { do: "move", by: move };
  if (press.key === " ") return { do: "previewPlay" };
  if (press.key === "Enter") return focus === "button" ? undefined : { do: "preview" };
  const digit = DIGIT.test(press.key) ? press.key : /^Digit([1-7])$/.exec(press.code)?.[1];
  if (digit) return { do: "panel", number: Number(digit) };
  return LETTERS[letterOf(press)];
}

/** The letter on the key, also where the layout writes Cyrillic, Thai or Korean. */
function letterOf(press: Pick<KeyPress, "key" | "code">): string {
  if (/^[a-z]$/i.test(press.key)) return press.key.toLowerCase();
  return /^Key([A-Z])$/.exec(press.code)?.[1]?.toLowerCase() ?? "";
}
