/** What the whole interface shares: settings, what is open, messages. */

import { listen } from "@tauri-apps/api/event";
import { createSignal } from "solid-js";
import { type AppInfo, type NoticeKind, type Settings, commands } from "./bindings";
import { setTexts, t, type TextKey } from "./texts";

/** What the window shows (docs/ui, rule 1): the TV, the library, the Workshop or the settings. */
export type View = "sing" | "songs" | "workshop" | "settings";
type PanelName = "Sessions";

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
/** The row "Sing · Songs · Workshop · Settings", hidden until Tab or the ☰. */
const [rowOpen, setRowOpen] = createSignal(false);
/** Where the settings were opened from: Esc goes back there. */
let beforeSettings: View = "sing";
const [panel, setPanel] = createSignal<PanelName | undefined>(undefined);
import type { SettingsPage } from "../../../packages/sofa/src/settings-host";
let firstPage: SettingsPage = "microphones";
export const settingsStart = () => firstPage;
export function openSettings(start: SettingsPage) {
  setView("settings", start);
}
const [aboutOpen, setAboutOpen] = createSignal(false);
export { aboutOpen, info, workshop, panel, rowOpen, setAboutOpen, setPanel, setRowOpen, settings, view };

export function setView(next: View, start: SettingsPage = "microphones") {
  firstPage = start;
  if (next === "settings" && view() !== "settings") beforeSettings = view();
  if (next === "songs") setWorkshop(false);
  if (next === "workshop") setWorkshop(true);
  setViewNow(next);
  applyTheme(next, settings().lightTheme);
  setRowOpen(false);
}

export const leaveSettings = () => setView(beforeSettings === "settings" ? "sing" : beforeSettings);

/** For `title`: nothing while the host has tooltips switched off. */
export const tip = (text: string | undefined) => (settings().tooltips && text ? text : undefined);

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
  applyTheme(view(), next.lightTheme);
}

function applyTheme(current: View, light: boolean) {
  document.documentElement.dataset.theme = light && (current === "songs" || current === "workshop") ? "light" : "dark";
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
/** `duringSong`: it changes the singing right now, and is shown also while a song runs (docs/ui, rule 2). */
export type Toast = {
  id: number;
  kind: NoticeKind | "Info";
  title: string;
  detail: string;
  translated?: readonly [TextKey, TextKey];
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
  title: string,
  detail = "",
  more: { translated?: Toast["translated"]; ms?: number; buttons?: readonly ToastButton[]; duringSong?: boolean } = {},
) {
  const id = ++lastToast;
  const toast = {
    id,
    kind,
    title,
    detail,
    ...(more.translated ? { translated: more.translated } : {}),
    buttons: more.buttons ?? [],
    duringSong: !!more.duringSong,
    ms: more.ms ?? (kind === "Warning" ? 8000 : 5000),
  };
  // The same message again replaces the first: a key pressed five times is one message
  setToasts((all) => [...all.filter((other) => other.title !== title || other.detail !== detail), toast]);
}

/** What the panels of packages/sofa need of the app. */
export const page = { t, tip, failed: (error: unknown) => say("Warning", String(error)) };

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
    say("Warning", String(error));
    return undefined;
  }
}
