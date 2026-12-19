import { Show, createEffect, onSettled } from "solid-js";
import { aboutOpen, attempt, leaveSettings, mode, panel, rowOpen, say, setPanel, setRowOpen, setShortcutsOpen, setView, shortcutsOpen, togglePanel, view } from "./app-state";
import { commands } from "./bindings";
import { Creator, CreatorBar, CreatorPage, coversTable } from "./creator/creator";
import { Fetching } from "./creator/fetching";
import { WorkshopPage, browsing } from "./creator/panel";
import { closeSong, edit, editing, setSetupOpen, setupOpen } from "./creator/state";
import { GameLayer } from "./game/game-layer";
import { Details } from "./library/details";
import { Library, LibraryBar, SEARCH_ID } from "./library/library";
import { SongMenu } from "./library/menu";
import { changeMark, detailsId, markOf, menu, openDetails, rowCount, select, selectedId, selectedRow, setMenu, songAt, songById, whyUnavailable } from "./library/state";
import { moved } from "./library/window";
import { SongLibrary } from "./library/songs";
import { enqueue, load } from "./party/state";
import { ConfirmLoad, WhoSings } from "./party/who";
import { AudioInputPanel } from "./panels/audio-input";
import { AudioOutputPanel } from "./panels/audio-output";
import { LayoutPanel } from "./panels/layout";
import { FaultOnWindow } from "./fault";
import { About } from "./panels/about";
import { FirstLanguage } from "./panels/first-language";
import { Shortcuts } from "./panels/shortcuts";
import { ScoresOnWindow, SessionsPanel } from "./panels/sessions";
import { CodeOnWindow, SongbookPanel } from "./panels/songbook";
import { SourcesPanel } from "./panels/sources";
import { type Action, type Focus, actionOf } from "./shortcuts";
import { FailureOnWindow } from "./sound/failure";
import { loadPreview, playOrPause, playerHost, previewHost, togglePlayer, turnVolume } from "./sound/player";
import { gameLayer } from "./game/state";
import { startNext } from "./tv/next";
import { Row } from "./tv/row";
import { PANELS, RoomWindow, isLocked } from "./tv/settings-page";
import { Tv } from "./tv/tv";
import { Toasts } from "./ui/toasts";

export function App() {
  createEffect(() => panel() === "Settings", open => {if(open){setPanel(undefined);setView("settings")}});
  createEffect(() => isLocked(panel()), (locked) => void (locked && setPanel(undefined)));
  // A song that starts, from here or from a phone, is followed by the TV: after it comes what comes next. The settings
  // lie over the game only when they are opened from the pause screen, after this.
  createEffect(() => !!gameLayer()?.isUp, (up) => void (up && view() !== "sing" && setView("sing")));
  onSettled(() => {
    let last: boolean | undefined;
    const report = () => {
      const controls = document.querySelectorAll<HTMLElement>("button,input,select,textarea,a[href],[role=button]");
      const visible = [...controls].some(el => el.getClientRects().length && getComputedStyle(el).visibility === "visible");
      if (visible !== last) {
        last = visible;
        void commands.reportTvControls(visible);
      }
    };
    const observer = new MutationObserver(report);
    observer.observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ["hidden", "class", "data-view"] });
    report();
    const catalogTab = (event:KeyboardEvent) => {
      if(event.key==="Tab" && (event.target as Element)?.closest?.(".uks-songs .catalog")) onKey(event);
    };
    window.addEventListener("keydown",catalogTab,true);
    window.addEventListener("keydown", onKey);
    return () => { observer.disconnect(); window.removeEventListener("keydown",catalogTab,true); window.removeEventListener("keydown", onKey); };
  });
  return (
    <div class="app" data-view={view()}>
      {/* Songs and the Workshop. It stays while the TV or the settings are in front, so the editor keeps what it has */}
      <div class="workshop-frame" style={{display:view()==="workshop"?"flex":"none"}}>
        <Show when={mode()==="creator" && !coversTable() && !browsing()}><WorkshopPage /></Show>
        <Show when={coversTable()}><CreatorPage /></Show>
      </div>
      <div class="ground" style={{ display: view() === "workshop" && browsing() && !coversTable() ? "" : "none" }}>
        <header class="top-bar">
          <LibraryBar />
        </header>
        <div class="corner-bar" />

        <main class="main">
          <Show when={mode() === "creator" && !coversTable()}>
            <CreatorBar />
          </Show>
          {/* The table stays, and keeps its place, while something else is open */}
          <div class="under-bar" style={{ display: coversTable() ? "none" : "" }}>
            <Library />
          </div>
          <Show when={mode()==="creator"}><div class="workshop-downloads"><Fetching /></div></Show>
        </main>

      </div>
      <Show when={view() === "songs"}><SongLibrary /></Show>
      <Show when={view() === "sing"}>
        <Tv />
      </Show>
      <Show when={view() === "settings"}>
        <RoomWindow />
      </Show>

      <Creator />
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
      <Show when={panel() === "Songbook"}>
        <SongbookPanel />
      </Show>
      <Show when={panel() === "Sessions"}>
        <SessionsPanel />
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
      <Row />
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
  if (event.defaultPrevented || document.querySelector("dialog[open],.uks-window")) return;
  const inEditor = view() === "workshop" && coversTable() && !!editing()?.session && !setupOpen();
  if (event.key === "Tab" && !event.ctrlKey && !event.metaKey && !event.altKey && !inEditor && takesTab()) {
    event.preventDefault();
    return setRowOpen(true);
  }
  if (event.key === "Escape" && rowOpen()) return setRowOpen(false);
  if (view() === "songs") return; // Songs owns navigation and shortcuts inside its table.
  if (view() === "sing") return tvKey(event);
  if (view() === "settings") return settingsKey(event);
  // The editor has its own keys, unless a panel is open over it
  if (inEditor && !(event.key === "Escape" && (panel() || menu()))) return;
  const action = actionOf(event, focusNow());
  if (!action || (coversTable() && !["panel", "close", "shortcuts"].includes(action.do))) return;
  if (mode() === "creator" && action.do.startsWith("preview") && action.do !== "preview") return;
  event.preventDefault();
  run(action);
}

/** Tab shows the row, except where it moves between a panel's fields. */
function takesTab() {
  const focused = document.activeElement;
  return !panel() && !menu() && !focused?.closest(".popover, .ukd-player, .view-row");
}

/** On the TV: Enter starts the next song. The game's keys with Ctrl, the panels by number, ? the shortcuts. */
const ON_TV = ["shortcuts", "close", "panel", "play", "stop", "home", "getReady", "skipForward", "skipToLyrics", "volume"];

function tvKey(event: KeyboardEvent) {
  if (event.key === "Enter" && !event.repeat && focusNow() !== "button" && !panel()) {
    event.preventDefault();
    return void startNext();
  }
  const action = actionOf(event, focusNow());
  if (!action || !ON_TV.includes(action.do) || (action.do === "volume" && action.of !== "Game")) return;
  event.preventDefault();
  run(action);
}

/** In the settings: Esc closes the open panel, then goes back. */
function settingsKey(event: KeyboardEvent) {
  const action = actionOf(event, focusNow());
  if (!action || !["shortcuts", "close", "panel"].includes(action.do)) return;
  event.preventDefault();
  if (action.do === "close" && !panel() && !menu()) return leaveSettings();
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
      const item = PANELS.find(({ key }) => key === action.number);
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
