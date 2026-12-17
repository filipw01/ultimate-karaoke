import { For, Show, createEffect, onSettled } from "solid-js";
import { type PanelName, aboutOpen, attempt, mode, panel, say, setMode, setPanel, setShortcutsOpen, shortcutsOpen, tip, togglePanel } from "./app-state";
import { Creator, CreatorBar, CreatorPage, coversTable } from "./creator/creator";
import { ProcessingPanel } from "./creator/panel";
import { leaveForDj } from "./creator/editor";
import { closeSong, edit, editing, setSetupOpen, setupOpen } from "./creator/state";
import { GameLayer } from "./displays/game-layer";
import { displays } from "./displays/state";
import { Details } from "./library/details";
import { Library, LibraryBar, SEARCH_ID } from "./library/library";
import { SongMenu } from "./library/menu";
import { changeMark, detailsId, markOf, menu, openDetails, rowCount, select, selectedId, selectedRow, setMenu, songAt, songById, whyUnavailable } from "./library/state";
import { moved } from "./library/window";
import { sessions } from "./party/sessions";
import { PartyPanel } from "./party/panel";
import { enqueue, isSinging, load } from "./party/state";
import { ConfirmLoad, WhoSings } from "./party/who";
import { AudioInputPanel } from "./panels/audio-input";
import { AudioOutputPanel } from "./panels/audio-output";
import { DisplaysPanel } from "./panels/displays";
import { LayoutPanel } from "./panels/layout";
import { SettingsPanel } from "./panels/settings";
import { FaultOnWindow } from "./fault";
import { About } from "./panels/about";
import { FirstLanguage } from "./panels/first-language";
import { Shortcuts } from "./panels/shortcuts";
import { ScoresOnWindow, SessionsPanel } from "./panels/sessions";
import { CodeOnWindow, SongbookPanel } from "./panels/songbook";
import { SourcesPanel } from "./panels/sources";
import { type Action, type Focus, actionOf } from "./shortcuts";
import { FailureOnWindow } from "./sound/failure";
import { PlayerOnWindow, PreviewAtTop, isPlayerOpen, loadPreview, playOrPause, playerHost, previewHost, togglePlayer, turnVolume } from "./sound/player";
import { isSongbookOpen } from "./sound/songbook";
import { type TextKey, t } from "./texts";
import { Icon, type IconName } from "./ui/icon";
import { Toasts } from "./ui/toasts";

/** Those with a key: the sessions came later, and the keys stayed what they were. */
const SIDEBAR: { icon: IconName; label: TextKey; panel: PanelName; key?: number }[] = [
  { icon: "table", label: "panel.Layout", panel: "Layout", key: 1 },
  { icon: "songs", label: "panel.Sources", panel: "Sources", key: 2 },
  { icon: "speaker", label: "panel.AudioOutput", panel: "AudioOutput", key: 3 },
  { icon: "mic", label: "panel.AudioInput", panel: "AudioInput", key: 4 },
  { icon: "tv", label: "panel.Displays", panel: "Displays", key: 5 },
  { icon: "phone", label: "panel.Songbook", panel: "Songbook", key: 6 },
  { icon: "leaderboard", label: "panel.Sessions", panel: "Sessions" },
  { icon: "settings", label: "panel.Settings", panel: "Settings", key: 7 },
];

const LIVE_TIPS: Partial<Record<PanelName, TextKey>> = { Songbook: "window.songbook_active", Sessions: "window.session_running" };
const isLive = (panel: PanelName) => (panel === "Songbook" && isSongbookOpen()) || (panel === "Sessions" && !!sessions()?.open);
/** Sound, microphones and displays aren't changed under a song that is sung. */
const isLocked = (panel: PanelName | undefined) => isSinging() && (panel === "AudioOutput" || panel === "AudioInput" || panel === "Displays");

export function App() {
  createEffect(() => isLocked(panel()), (locked) => void (locked && setPanel(undefined)));
  onSettled(() => {
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });
  return (
    <div class="app">
      <div class="ground">
        <nav class="sidebar">
          <button
            type="button"
            aria-label={t("shortcuts.game_player")}
            aria-pressed={isPlayerOpen() ? "true" : "false"}
            title={tip(`${t("shortcuts.game_player")} (G)`)}
            onClick={() => togglePlayer()}
          >
            <Icon name="playCircle" />
          </button>
          <For each={SIDEBAR}>
            {(item) => (
              <button
                type="button"
                aria-label={t(item.label)}
                aria-expanded={panel() === item.panel ? "true" : "false"}
                class={{ live: isLive(item.panel), single: item.panel === "Displays" && !!displays()?.isSingleScreen }}
                title={tip(`${t(isLive(item.panel) ? LIVE_TIPS[item.panel]! : item.label)}${item.key ? ` (${item.key})` : ""}`)}
                disabled={isLocked(item.panel)}
                onClick={() => togglePanel(item.panel)}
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
            <PreviewAtTop />
            <PartyPanel />
          </Show>
        </aside>
      </div>

      <Creator />
      <PlayerOnWindow />
      <WhoSings />
      <ConfirmLoad />

      <Show when={panel() === "Layout"}>
        <LayoutPanel />
      </Show>
      <Show when={panel() === "Sources"}>
        <SourcesPanel />
      </Show>
      <Show when={panel() === "AudioOutput"}>
        <AudioOutputPanel />
      </Show>
      <Show when={panel() === "AudioInput"}>
        <AudioInputPanel />
      </Show>
      <Show when={panel() === "Displays"}>
        <DisplaysPanel />
      </Show>
      <Show when={panel() === "Songbook"}>
        <SongbookPanel />
      </Show>
      <Show when={panel() === "Sessions"}>
        <SessionsPanel />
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
      <Show when={aboutOpen()}>
        <About />
      </Show>
      <ScoresOnWindow />
      <FailureOnWindow />
      <FaultOnWindow />
      <FirstLanguage />
      <CodeOnWindow />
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
  if (mode() === "creator" && action.do.startsWith("preview") && action.do !== "preview") return;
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
      const item = SIDEBAR.find(({ key }) => key === action.number);
      return void (item && !isLocked(item.panel) && togglePanel(item.panel));
    }
    case "preview":
      return mode() === "creator" ? void edit(songAt(selectedRow())) : void (song && isPlayable() && loadPreview(song));
    case "queue":
      return mode() === "dj" ? void (song && isPlayable() && enqueue(song)) : undefined;
    case "load":
      return mode() === "dj" ? void (song && isPlayable() && load({ Library: song })) : undefined;
    case "details":
      return void (song && openDetails(song));
    case "favourite":
      return void (song && changeMark(song, { favourite: !markOf(song).favourite }));
    case "shortcuts":
      return void setShortcutsOpen(true);
    case "close":
      return closeAll();
    case "gamePlayer":
      return togglePlayer();
    case "play":
      return playOrPause();
    case "volume":
      return turnVolume(action.of, action.up);
    case "previewPlay":
      return void attempt(previewHost.toggle());
    case "previewQueue":
      return void attempt(previewHost.addToQueue());
    case "previewLoad":
      return void attempt(previewHost.loadIntoGame());
    default:
      return void attempt(playerHost[action.do]());
  }
}

/** A key has no greyed button to look at, so it says why. */
function isPlayable() {
  const why = whyUnavailable(songAt(selectedRow()));
  if (why) say("Info", why);
  return !why;
}

function closeAll() {
  if (!menu() && !panel() && coversTable()) {
    if (setupOpen()) setSetupOpen(false);
    else if (editing()) closeSong();
  }
  setMenu(undefined);
  setPanel(undefined);
}
