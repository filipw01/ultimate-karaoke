import { For, Show, onSettled } from "solid-js";
import { type PanelName, mode, notYet, panel, setMode, setPanel, setShortcutsOpen, shortcutsOpen, tip, togglePanel } from "./app-state";
import { Creator, CreatorBar, CreatorPage, coversTable } from "./creator/creator";
import { ProcessingPanel } from "./creator/panel";
import { leaveForDj } from "./creator/editor";
import { closeSong, edit, editing, setSetupOpen, setupOpen } from "./creator/state";
import { GameLayer } from "./displays/game-layer";
import { Details } from "./library/details";
import { Library, LibraryBar, SEARCH_ID } from "./library/library";
import { SongMenu } from "./library/menu";
import { changeMark, detailsId, markOf, menu, openDetails, rowCount, select, selectedId, selectedRow, setMenu, songAt, songById } from "./library/state";
import { moved } from "./library/window";
import { PartyPanel } from "./party/panel";
import { enqueue, load } from "./party/state";
import { ConfirmLoad, WhoSings } from "./party/who";
import { LayoutPanel } from "./panels/layout";
import { SettingsPanel } from "./panels/settings";
import { Shortcuts } from "./panels/shortcuts";
import { SourcesPanel } from "./panels/sources";
import { type Action, type Focus, actionOf } from "./shortcuts";
import { type TextKey, t } from "./texts";
import { Icon, type IconName } from "./ui/icon";
import { Toasts } from "./ui/toasts";

/** In the order of the keys 1 to 7. Without a panel: not built yet. */
const SIDEBAR: { icon: IconName; label: TextKey; panel?: PanelName }[] = [
  { icon: "table", label: "panel.Layout", panel: "Layout" },
  { icon: "songs", label: "panel.Sources", panel: "Sources" },
  { icon: "speaker", label: "panel.AudioOutput" },
  { icon: "mic", label: "panel.AudioInput" },
  { icon: "tv", label: "panel.Displays" },
  { icon: "phone", label: "panel.Songbook" },
  { icon: "settings", label: "panel.Settings", panel: "Settings" },
];

export function App() {
  onSettled(() => {
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });
  return (
    <div class="app">
      <div class="ground">
        <nav class="sidebar">
          <button type="button" title={tip(`${t("shortcuts.game_player")} (G) – ${t("app.not_yet")}`)} disabled>
            <Icon name="playCircle" />
          </button>
          <For each={SIDEBAR}>
            {(item, index) => (
              <button
                type="button"
                aria-label={t(item.label)}
                aria-expanded={item.panel && panel() === item.panel ? "true" : "false"}
                disabled={!item.panel}
                title={tip(`${t(item.label)} (${index() + 1})${item.panel ? "" : ` – ${t("app.not_yet")}`}`)}
                onClick={() => item.panel && togglePanel(item.panel)}
              >
                <Icon name={item.icon} />
              </button>
            )}
          </For>
        </nav>

        <header class="top-bar">
          <LibraryBar />
        </header>
        <div class="mode-bar">
          <div class="segments">
            <button type="button" aria-pressed={mode() === "dj" ? "true" : "false"} onClick={() => void leaveForDj()}>
              {t("mode.dj")}
            </button>
            <button type="button" aria-pressed={mode() === "creator" ? "true" : "false"} onClick={() => setMode("creator")}>
              {t("mode.creator")}
            </button>
          </div>
        </div>

        <main class="main">
          <Show when={mode() === "creator" && !coversTable()}>
            <CreatorBar />
          </Show>
          {/* The table stays, and keeps its place, while something else is open */}
          <div class="under-bar" style={{ display: coversTable() ? "none" : "" }}>
            <Library />
          </div>
          <Show when={coversTable()}>
            <CreatorPage />
          </Show>
        </main>

        <aside class="right-panel">
          <Show when={mode() === "dj"} fallback={<ProcessingPanel />}>
            <p class="small muted">{t("preview.preview_player")}: {t("app.not_yet")}</p>
            <PartyPanel />
          </Show>
        </aside>
      </div>

      <Creator />
      <WhoSings />
      <ConfirmLoad />

      <Show when={panel() === "Layout"}>
        <LayoutPanel />
      </Show>
      <Show when={panel() === "Sources"}>
        <SourcesPanel />
      </Show>
      <Show when={panel() === "Settings"}>
        <SettingsPanel />
      </Show>
      <Show when={menu()} keyed>
        {(open) => <SongMenu song={open.song} x={open.x} y={open.y} />}
      </Show>
      <Show when={songById(detailsId())}>{(song) => <Details song={song()} />}</Show>
      <Show when={shortcutsOpen()}>
        <Shortcuts />
      </Show>
      <Toasts />
      <GameLayer />
    </div>
  );
}

function focusNow(): Focus {
  const element = document.activeElement;
  if (element instanceof HTMLInputElement || element instanceof HTMLTextAreaElement) return "text";
  return element instanceof HTMLButtonElement ? "button" : "page";
}

/** All shortcuts are here, on the window: never on the toolkit's side, which sees keys a text field needs. */
function onKey(event: KeyboardEvent) {
  // A dialog has its own keys, Escape is one of them
  if (event.defaultPrevented || document.querySelector("dialog[open]")) return;
  // The editor has its own keys, unless a panel is open over it
  if (coversTable() && editing()?.session && !setupOpen() && !(event.key === "Escape" && (panel() || menu()))) return;
  const action = actionOf(event, focusNow());
  if (!action || (coversTable() && !["panel", "close", "shortcuts"].includes(action.do))) return;
  event.preventDefault();
  run(action);
}

function run(action: Action) {
  const song = selectedId();
  switch (action.do) {
    case "search": {
      closeAll();
      const field = document.getElementById(SEARCH_ID) as HTMLInputElement | null;
      field?.focus();
      return field?.select();
    }
    case "move":
      // The focus of a clicked button would take the next Enter
      (document.activeElement as HTMLElement | null)?.blur();
      return void select(songAt(moved(selectedRow(), action.by, rowCount()))?.id);
    case "panel": {
      const item = SIDEBAR[action.number - 1];
      return item?.panel ? void togglePanel(item.panel) : notYet();
    }
    case "preview":
      return mode() === "creator" ? void edit(songAt(selectedRow())) : notYet();
    case "queue":
      return mode() === "dj" ? void (song && enqueue(song)) : undefined;
    case "load":
      return mode() === "dj" ? void (song && load({ Library: song })) : undefined;
    case "details":
      return void (song && openDetails(song));
    case "favourite":
      return void (song && changeMark(song, { favourite: !markOf(song).favourite }));
    case "shortcuts":
      return void setShortcutsOpen(true);
    case "close":
      return closeAll();
    default:
      return notYet();
  }
}

function closeAll() {
  if (!menu() && !panel() && coversTable()) {
    if (setupOpen()) setSetupOpen(false);
    else if (editing()) closeSong();
  }
  setMenu(undefined);
  setPanel(undefined);
}
