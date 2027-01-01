/** What the whole interface shares: settings, what is open, messages. */

import { listen } from "@tauri-apps/api/event";
import { createSignal } from "solid-js";
import { EngineError } from "@uk/engine-client";
import { type AppInfo, type NoticeKind, type Said, type Settings, commands } from "./bindings";
import type { SettingsPage } from "../../../packages/sofa/src/settings-host";
import { setTexts, t, type TextKey } from "./texts";

/** The place that is shown (docs/ui, rule 1). */
export type View = "sing" | "songs" | "sessions" | "workshop" | "settings";
/** What can be shown in a place. It stays when one leaves and comes back; only `ended` does not. */
export type Targets = {
  sing: Record<never, never>;
  songs: { song?: string | undefined; /** Nobody chose it: "Another one" is there. */ isSurprise?: boolean | undefined };
  /** `ended`: it has just ended, and shows without the list until somebody goes elsewhere (rule 19). */
  sessions: { evening?: number | "all" | undefined; ended?: boolean };
  workshop: { page?: "list" | "table" };
  settings: { page?: SettingsPage };
};

const [info, setInfo] = createSignal<AppInfo | undefined>(undefined);
const [settings, setSettings] = createSignal<Settings>({
  lightTheme: false,
  tooltips: true,
  columns: [],
  showBroken: true,
  showBlacklisted: true,
  noteBarStyle: "White",
  gridLines: true,
  reduceEffects: false,
});
const [workshop, setWorkshop] = createSignal(false);
const [view, setViewNow] = createSignal<View>("sing");
const [targets, setTargets] = createSignal<Partial<Targets>>({});
export const target = <P extends View>(place: P): Targets[P] => targets()[place] ?? ({} as Targets[P]);
export const openSettings = (page: SettingsPage) => setView("settings", { page });
const [aboutOpen, setAboutOpen] = createSignal(false);
export { aboutOpen, info, workshop, setAboutOpen, settings, view };

/** For everybody outside the Workshop's editor: `go` of shell/places.ts, which saves first. */
export function setView<P extends View>(next: P, target?: Targets[P]) {
  setTargets((all) => ({
    ...all,
    sessions: { ...all.sessions, ended: next === "sessions" && view() === "sessions" && !!all.sessions?.ended },
    ...(target && { [next]: target }),
  }));
  if (next === "songs") setWorkshop(false);
  if (next === "workshop") setWorkshop(true);
  setViewNow(() => next);
}

/** Of what the Workshop puts in its place, and of its windows. The editor's canvas reads it from the page itself. */
export const workshopTheme = () => (settings().lightTheme ? "light" : "dark");

/** For `title`: nothing while the host has tooltips switched off. */
export const tip = (text: string | undefined) => (settings().tooltips && text ? text : undefined);

/** The app's name, told apart from the installed release's. */
export const appName = () => `${t("tv.brand")}${info()?.development ? " Dev" : ""}`;

export async function start(): Promise<AppInfo> {
  const info = await commands.appInfo();
  setTexts(await commands.appTexts(navigator.language));
  setInfo(info);
  showSettings(info.settings);
  await listen<string>("room-changed", async ({ payload }) => {
    if (payload === "language") setTexts(await commands.appTexts(navigator.language));
    if (payload === "room_effects") showSettings((await commands.appInfo()).settings);
  });
  return info;
}

function showSettings(next: Settings) {
  setSettings(next);
  document.documentElement.dataset.workTheme = next.lightTheme ? "light" : "dark";
}

/** Shows the change at once, then saves it. */
export async function changeSettings(change: Partial<Settings>) {
  const next = { ...settings(), ...change };
  showSettings(next);
  await attempt(commands.saveSettings(next));
}

export async function chooseLanguage(code: string) {
  const texts = await attempt(commands.chooseLanguage(code));
  if (texts) setTexts(texts);
}

// --- Messages ---

export type ToastButton = { label: string; act: () => void };
/** A text of a message: as it is, or made again in the language of the moment, so the message follows a change of
 * language. */
export type Words = string | (() => string);
export const words = (said: Words): string => (typeof said === "function" ? said() : said);
/** A notice of the core: made again of its key where it has one. */
export const fromSaid = (said: Said): Words =>
  said.key ? () => t(said.key as TextKey, ...said.args) + said.after : said.text;
/** `duringSong`: it changes the singing right now, and is shown also while a song runs (docs/ui, rule 2). `details`:
 * the raw words of an error, folded away. */
export type Toast = {
  id: number;
  kind: NoticeKind | "Info";
  title: Words;
  detail: Words;
  details?: string;
  buttons: readonly ToastButton[];
  duringSong: boolean;
  ms: number;
};

const [toasts, setToasts] = createSignal<readonly Toast[]>([]);
export { toasts };
let lastToast = 0;

export const dismiss = (id: number) => setToasts((all) => all.filter((toast) => toast.id !== id));

/** With buttons it needs more time. Its time begins when it is seen: what waits for the end of a song is not missed. */
export function say(
  kind: Toast["kind"],
  title: Words,
  detail: Words = "",
  more: { details?: string; ms?: number; buttons?: readonly ToastButton[]; duringSong?: boolean } = {},
) {
  const id = ++lastToast;
  const toast = {
    id,
    kind,
    title,
    detail,
    ...(more.details ? { details: more.details } : {}),
    buttons: more.buttons ?? [],
    duringSong: !!more.duringSong,
    ms: more.ms ?? (kind === "Warning" ? 8000 : 5000),
  };
  // The same message again replaces the first: a key pressed five times is one message
  const same = (other: Toast) => words(other.title) === words(title) && words(other.detail) === words(detail);
  setToasts((all) => [...all.filter((other) => !same(other)), toast]);
}

/** What went wrong, told in a person's words: an error of the song engine as "The song engine could not do this", its
 * raw words under "Details" and in the log. */
export function sayProblem(error: unknown) {
  if (error instanceof EngineError) {
    void commands.logProblem(String(error)).catch(() => {});
    return say("Warning", () => t("engine.failed"), () => t("engine.failed_detail"), { details: `${error.status}: ${error.detail}` });
  }
  say("Warning", String(error));
}

/** What the panels of packages/sofa need of the app. */
export const page = { t, tip, failed: sayProblem };

type Answering<H> = {
  [K in keyof H]: H[K] extends (...args: infer A) => Promise<void> ? (...args: A) => Promise<unknown> : H[K];
};
/** What a panel calls: commands answer null where it waits for nothing. */
export const hostOf = <H>(host: Answering<H>) => host as H;

/** Waits for a command; what went wrong is told to the host, and the answer is undefined. */
export async function attempt<T>(work: Promise<T>): Promise<T | undefined> {
  try {
    return await work;
  } catch (error) {
    sayProblem(error);
    return undefined;
  }
}
