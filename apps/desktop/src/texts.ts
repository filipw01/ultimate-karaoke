import { createSignal } from "solid-js";
import type game from "@uk/game-view/languages/en.json";
import type panels from "@uk/sofa/languages/en.json";
import type creator from "@uk/creator-panels/languages/en.json";
import type editor from "@uk/editor/languages/en.json";
import type en from "../../../languages/en.json";
import type { Texts } from "./bindings";
import { type TextArg, fill } from "./format.ts";

/** A key of `languages/en.json` or of a package's file: a wrong one does not compile. */
export type TextKey = keyof typeof en | keyof typeof game | keyof typeof editor | keyof typeof panels | keyof typeof creator;

const [texts, setTexts] = createSignal<Texts | undefined>(undefined);
export { setTexts };
export const language = () => texts()?.language ?? "en";

export function lookUp(texts: Texts | undefined, key: TextKey): string {
  return texts ? (texts.texts[key] ?? `⟦${key}⟧`) : "";
}

/** The text in the interface's language. Read it in JSX or a memo: then it changes with the language. */
export const t = (key: TextKey, ...args: TextArg[]): string => fill(lookUp(texts(), key), args, language());

export const number = (value: number) => fill("{0:N0}", [value], language());
