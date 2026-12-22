import { Show, createEffect, onSettled } from "solid-js";
import {
  aboutOpen,
  attempt,
  leaveSettings,
  workshop,
  panel,
  rowOpen,
  setPanel,
  setRowOpen,
  openSettings,
  setView,
  view,
} from "./app-state";
import { commands } from "./bindings";
import { Creator, CreatorPage, coversTable } from "./creator/creator";
import { Fetching } from "./creator/fetching";
import { WorkshopPage, browsing } from "./creator/panel";
import { closeSong, edit, editing, setSetupOpen, setupOpen } from "./creator/state";
import { GameLayer } from "./game/game-layer";
import { Details } from "./library/details";
import { SongMenu } from "./library/menu";
import {
  changeMark,
  detailsId,
  markOf,
  menu,
  openDetails,
  rowCount,
  select,
  selectedId,
  selectedRow,
  setMenu,
  songAt,
  songById,
} from "./library/state";
import { moved } from "./library/window";
import { SongLibrary, WorkshopSongs } from "./library/songs";
import { ConfirmLoad, WhoSings } from "./party/who";
import { FaultOnWindow } from "./fault";
import { About } from "./panels/about";
import { FirstLanguage } from "./panels/first-language";
import { EndEvening, ScoresOnWindow, SessionsPanel } from "./panels/sessions";
import { CodeOnWindow } from "./panels/songbook";
import { askEnd, openScores } from "./party/sessions";
import { isSinging } from "./party/state";
import { PAGES } from "@uk/sofa";
import { type Action, type Focus, actionOf } from "./shortcuts";
import { FailureOnWindow } from "./sound/failure";
import { playOrPause, playerHost, turnVolume } from "./sound/player";
import { gameLayer } from "./game/state";
import { otherMusic, switchMusic } from "./tv/music";
import { startNext } from "./tv/next";
import { Row } from "./tv/row";
import { RoomWindow } from "./tv/settings-page";
import { Tv } from "./tv/tv";
import { Toasts } from "./ui/toasts";

export function App() {
  // A song that starts, from here or from a phone, is followed by the TV: after it comes what comes next. The settings
  // lie over the game only when they are opened from the pause screen, after this.
  createEffect(
    () => !!gameLayer()?.isUp,
    (up) => {
      if (!up) return;
      openScores(undefined);
      askEnd(false);
      setPanel(undefined);
      if (view() !== "sing") setView("sing");
    },
  );
  onSettled(() => {
    let last: boolean | undefined;
    const report = () => {
      const controls = document.querySelectorAll<HTMLElement>("button,input,select,textarea,a[href],[role=button]");
      const visible = [...controls].some((el) => el.getClientRects().length && getComputedStyle(el).visibility === "visible");
      if (visible !== last) {
        last = visible;
        void commands.reportTvControls(visible);
      }
    };
    const observer = new MutationObserver(report);
    observer.observe(document.body, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ["hidden", "class", "data-view"],
    });
    report();
    const catalogTab = (event: KeyboardEvent) => {
      if (event.key === "Tab" && (event.target as Element)?.closest?.(".uks-songs .catalog")) onKey(event);
    };
    window.addEventListener("keydown", catalogTab, true);
    window.addEventListener("keydown", onKey);
    return () => {
      observer.disconnect();
      window.removeEventListener("keydown", catalogTab, true);
      window.removeEventListener("keydown", onKey);
    };
  });
  return (
    <div class="app" data-view={view()}>
      {/* Songs and the Workshop. It stays while the TV or the settings are in front, so the editor keeps what it has */}
      {/* Not while the songs' table is open in its place: it would push the table below the window */}
      <div class="workshop-frame" style={{ display: view() === "workshop" && (!browsing() || coversTable()) ? "flex" : "none" }}>
        <Show when={workshop() && !coversTable() && !browsing()}>
          <WorkshopPage />
        </Show>
        <Show when={coversTable()}>
          <CreatorPage />
        </Show>
      </div>
      {/* The Workshop's songs, in the table of the Songs page */}
      <div class="ground workshop-table" style={{ display: view() === "workshop" && browsing() && !coversTable() ? "" : "none" }}>
        <WorkshopSongs />
        <div class="workshop-downloads">
          <Fetching />
        </div>
      </div>
      <Show when={view() === "songs"}>
        <SongLibrary />
      </Show>
      <Show when={view() === "sing"}>
        <Tv />
      </Show>
      <Show when={view() === "settings"}>
        <RoomWindow />
      </Show>

      <Creator />
      <WhoSings />
      <ConfirmLoad />

      <Show when={panel() === "Sessions"}>
        <SessionsPanel />
      </Show>

      <Show when={menu()} keyed>
        {(open) => <SongMenu song={open.song} x={open.x} y={open.y} />}
      </Show>
      <Show when={songById(detailsId())}>{(song) => <Details song={song()} />}</Show>
      <Show when={aboutOpen()}>
        <About />
      </Show>
      <ScoresOnWindow />
      <EndEvening />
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
  if (view() === "songs" && event.key === "Escape" && panel()) return setPanel(undefined);
  if (view() === "songs") {
    const action = actionOf(event, focusNow());
    if (action?.do === "music" || action?.do === "musicOther") run(action);
    return; // Songs owns navigation and the other shortcuts inside its table.
  }
  if (view() === "sing") return tvKey(event);
  if (view() === "settings") return settingsKey(event);
  // The editor has its own keys, unless a panel is open over it
  if (inEditor && !(event.key === "Escape" && (panel() || menu()))) return;
  const action = actionOf(event, focusNow());
  if (!action || action.do === "music" || action.do === "musicOther" || (coversTable() && !["panel", "close", "shortcuts"].includes(action.do))) return;
  event.preventDefault();
  run(action);
}

/** Tab shows the row, except where it moves between a panel's fields. */
function takesTab() {
  const focused = document.activeElement;
  return !panel() && !menu() && !focused?.closest(".popover, .ukd-player, .view-row");
}

/** On the TV: Enter starts the next song. The game's keys with Ctrl, the panels by number, ? the shortcuts. */
const ON_TV = ["shortcuts", "close", "panel", "play", "stop", "skipForward", "skipToLyrics", "volume", "music", "musicOther"];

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
      // The search of the songs' table on screen: the Songs page's or the Workshop's
      const field = [...document.querySelectorAll<HTMLInputElement>('.uks-songs input[type="search"]')].find((el) => el.offsetParent);
      field?.focus();
      return field?.select();
    }
    case "move":
      // The focus of a clicked button would take the next Enter
      (document.activeElement as HTMLElement | null)?.blur();
      return void select(songAt(moved(selectedRow(), action.by, rowCount()))?.id);
    case "panel": {
      // The settings' pages in the order they are listed.
      const page = PAGES[action.number - 1];
      if (page && !isSinging()) openSettings(page);
      return;
    }
    case "edit":
      return void edit(songAt(selectedRow()));
    case "details":
      return void (song && openDetails(song));
    case "favourite":
      return void (song && changeMark(song, { favourite: !markOf(song).favourite }));
    case "shortcuts":
      return void openSettings("shortcuts");
    case "close":
      return closeAll();
    case "play":
      return playOrPause();
    case "volume":
      return turnVolume(action.of, action.up);
    case "music":
      return switchMusic();
    case "musicOther":
      return otherMusic();
    default:
      return void attempt(playerHost[action.do]());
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
