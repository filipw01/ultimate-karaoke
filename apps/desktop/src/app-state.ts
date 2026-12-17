/** What the whole interface shares: settings, what is open, messages. */

import { createSignal } from "solid-js";
import { type AppInfo, type NoticeKind, type Settings, commands } from "./bindings";
import { setTexts, t } from "./texts";

export type Mode = "dj" | "creator";
export type PanelName = "Layout" | "Sources" | "AudioOutput" | "AudioInput" | "Displays" | "Songbook" | "Sessions" | "Settings";

const [info, setInfo] = createSignal<AppInfo | undefined>(undefined);
const [settings, setSettings] = createSignal<Settings>({
  lightTheme: false, tooltips: true, columns: [], showBroken: true, showBlacklisted: true,
  noteBarStyle: "White", gridLines: true, reduceEffects: false,
});
const [mode, setMode] = createSignal<Mode>("dj");
const [panel, setPanel] = createSignal<PanelName | undefined>(undefined);
const [shortcutsOpen, setShortcutsOpen] = createSignal(false);
const [aboutOpen, setAboutOpen] = createSignal(false);
export { aboutOpen, info, mode, panel, setAboutOpen, setMode, setPanel, setShortcutsOpen, settings, shortcutsOpen };

export const togglePanel = (name: PanelName) => setPanel((now) => (now === name ? undefined : name));

/** For `title`: nothing while the DJ has tooltips switched off. */
export const tip = (text: string | undefined) => (settings().tooltips && text ? text : undefined);

export async function start(): Promise<AppInfo> {
  const info = await commands.appInfo();
  setTexts(await commands.appTexts(navigator.language));
  setInfo(info);
  showSettings(info.settings);
  return info;
}

function showSettings(next: Settings) {
  setSettings(next);
  document.documentElement.dataset.theme = next.lightTheme ? "light" : "dark";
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
export type Toast = { id: number; kind: NoticeKind | "Info"; title: string; detail: string; buttons: readonly ToastButton[] };

const [toasts, setToasts] = createSignal<readonly Toast[]>([]);
export { toasts };
let lastToast = 0;

export const dismiss = (id: number) => setToasts((all) => all.filter((toast) => toast.id !== id));

/** With buttons it needs more time. */
export function say(kind: Toast["kind"], title: string, detail = "", more: { ms?: number; buttons?: readonly ToastButton[] } = {}) {
  const id = ++lastToast;
  // The same message again replaces the first: a key pressed five times is one message
  setToasts((all) => [...all.filter((toast) => toast.title !== title || toast.detail !== detail), { id, kind, title, detail, buttons: more.buttons ?? [] }]);
  setTimeout(() => dismiss(id), more.ms ?? (kind === "Warning" ? 8000 : 5000));
}

/** What the panels of packages/dj-panels need of the app. */
export const page = { t, tip, failed: (error: unknown) => say("Warning", String(error)) };

type Answering<H> = { [K in keyof H]: H[K] extends (...args: infer A) => Promise<void> ? (...args: A) => Promise<unknown> : H[K] };
/** What a panel calls: commands answer null where it waits for nothing. */
export const hostOf = <H>(host: Answering<H>) => host as H;

/** Waits for a command; what went wrong is told to the DJ, and the answer is undefined. */
export async function attempt<T>(work: Promise<T>): Promise<T | undefined> {
  try {
    return await work;
  } catch (error) {
    say("Warning", String(error));
    return undefined;
  }
}
