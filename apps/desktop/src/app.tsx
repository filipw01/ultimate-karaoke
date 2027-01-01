import { Show, createEffect, onSettled } from "solid-js";
import { aboutOpen, attempt, openSettings, setView, view, workshop, workshopTheme } from "./app-state";
import { commands } from "./bindings";
import { Creator, CreatorPage, coversTable, editorFills } from "./creator/creator";
import { Fetching } from "./creator/fetching";
import { WorkshopPage } from "./creator/panel";
import { AllSongs } from "./creator/table";
import { browse, browsing, closeSong, edit, editing, setSetupOpen, setupOpen } from "./creator/state";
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
import { SongsHere } from "./library/place";

import { ConfirmLoad, WhoSings } from "./party/who";
import { FaultOnWindow } from "./fault";
import { About } from "./panels/about";
import { FirstFolder } from "./panels/first-folder";
import { FirstLanguage } from "./panels/first-language";
import { EndEvening, RemoveSession, RemoveSinger, SessionsPage } from "./panels/sessions";
import { CodeOnWindow } from "./panels/songbook";
import { askEnd, askRemove, askRemoveSession } from "./party/sessions";
import { PAGES } from "@uk/sofa";
import { Shell } from "./shell/shell";
import { goBack, held, onBack, songRuns } from "./shell/places";
import { type Action, type Focus, actionOf } from "./shortcuts";
import { FailureOnWindow } from "./sound/failure";
import { playOrPause, playerHost, turnVolume } from "./sound/player";
import { gameLayer } from "./game/state";
import { startNext } from "./tv/next";
import { RoomWindow } from "./tv/settings-page";
import { Tv } from "./tv/tv";
import { Toasts } from "./ui/toasts";

export function App() {
  // A song that starts or goes on, from here or from a phone, is followed by the TV: after it comes what comes next. The
  // other places are there again while it is paused.
  createEffect(
    () => songRuns() && !!gameLayer()?.isUp,
    (runs) => {
      if (!runs) return;
      askEnd(false);
      askRemove(undefined);
      askRemoveSession(undefined);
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
    window.addEventListener("keydown", onKey);
    return () => {
      observer.disconnect();
      window.removeEventListener("keydown", onKey);
    };
  });
  return (
    <div class="app" data-view={view()} data-held={held() ? "true" : undefined}>
      <Shell filled={editorFills()}>
        <Show when={view() === "sing"}>
          <Tv />
        </Show>
        <Show when={view() === "songs"}>
          <SongsHere />
        </Show>
        <Show when={view() === "sessions"}>
          <SessionsPage />
        </Show>
        <WorkshopPlace />
        <Show when={view() === "settings"}>
          <RoomWindow />
        </Show>
      </Shell>

      {/* The Workshop's windows are as light as its place, or as dark as the editor they lie over */}
      <div class="workshop-windows" data-theme={placeTheme()}>
        <Creator />
        <Show when={menu()} keyed>
          {(open) => <SongMenu song={open.song} x={open.x} y={open.y} />}
        </Show>
        <Show when={songById(detailsId())}>{(song) => <Details song={song()} />}</Show>
      </div>
      <WhoSings />
      <ConfirmLoad />
      <Show when={aboutOpen()}>
        <About />
      </Show>
      <EndEvening />
      <RemoveSinger />
      <RemoveSession />
      <FailureOnWindow />
      <FaultOnWindow />
      <FirstFolder />
      <FirstLanguage />
      <CodeOnWindow />
      <Toasts />
      <GameLayer />
    </div>
  );
}

/** The light theme is for the Workshop's cards and windows. The editor has the whole window and is dark, as the rest of the app. */
const placeTheme = () => (editorFills() ? "dark" : workshopTheme());

/** It stays while another place is shown, so the editor keeps what it has. */
function WorkshopPlace() {
  onBack(() => {
    if (view() !== "workshop") return false;
    if (menu()) setMenu(undefined);
    else if (setupOpen()) setSetupOpen(false);
    else if (editing()) closeSong();
    else if (browsing()) browse(false);
    else return false;
    return true;
  });
  return (
    <div class="workshop-place" data-theme={placeTheme()} style={{ display: view() === "workshop" ? "" : "none" }}>
      {/* Not while the songs' table is open in its place: it would push the table below the window */}
      <div class="workshop-frame" style={{ display: !browsing() || coversTable() ? "flex" : "none" }}>
        <Show when={workshop() && !coversTable() && !browsing()}>
          <WorkshopPage />
        </Show>
        <Show when={coversTable()}>
          <CreatorPage />
        </Show>
      </div>
      {/* All songs, to edit */}
      <div class="workshop-table" style={{ display: browsing() && !coversTable() ? "" : "none" }}>
        <AllSongs />
        <div class="workshop-downloads">
          <Fetching />
        </div>
      </div>
    </div>
  );
}

function focusNow(): Focus {
  const element = document.activeElement;
  if (element instanceof HTMLInputElement || element instanceof HTMLTextAreaElement) return "text";
  return element instanceof HTMLButtonElement ? "button" : "page";
}

/** All shortcuts are here, on the window: never on the toolkit's side, which sees keys a text field needs. Tab is the browser's own. */
function onKey(event: KeyboardEvent) {
  // A dialog has its own keys, Escape is one of them; so have the game and the pause screen
  if (event.defaultPrevented || document.querySelector("dialog[open]") || songRuns() || (held() && view() === "sing")) return;
  const inEditor = view() === "workshop" && coversTable() && !!editing()?.session && !setupOpen();
  // The editor has its own keys, unless the menu is open over it
  if (inEditor && !(event.key === "Escape" && menu())) return;
  if (event.key === "Escape" && !event.repeat) {
    event.preventDefault();
    return goBack();
  }
  if (view() === "sing") return tvKey(event);
  const action = actionOf(event, focusNow());
  if (!action || !keysOf(view()).includes(action.do)) return;
  event.preventDefault();
  run(action);
}

/** What the keys do in the other places. The songs' table has its own for what is chosen in it. */
const IN_PLACE = ["shortcuts", "panel"];
const IN_SONGS = [...IN_PLACE, "search", "play", "stop", "skipForward", "skipToLyrics", "volume"];
const IN_WORKSHOP = [...IN_SONGS, "move", "edit", "details", "favourite"];
const keysOf = (place: string) => (place === "songs" ? IN_SONGS : place === "workshop" && !coversTable() ? IN_WORKSHOP : IN_PLACE);

/** On the TV: Enter starts the next song, also for somebody who has just chosen Sing in the row. The game's keys with Ctrl, the settings by number, ? the shortcuts. */
const ON_TV = ["shortcuts", "panel", "play", "stop", "skipForward", "skipToLyrics", "volume"];

function tvKey(event: KeyboardEvent) {
  if (event.key === "Enter" && !event.repeat && (focusNow() !== "button" || document.activeElement?.matches(".places [aria-current]"))) {
    event.preventDefault();
    return void startNext();
  }
  const action = actionOf(event, focusNow());
  if (!action || !ON_TV.includes(action.do)) return;
  event.preventDefault();
  run(action);
}

function run(action: Action) {
  const song = selectedId();
  switch (action.do) {
    case "search": {
      setMenu(undefined);
      // The search on screen: of the page "Songs" or of the Workshop's table
      const field = [...document.querySelectorAll<HTMLInputElement>('.ukp-edit input[type="search"], .ukp-songs [data-do="search"]')].find((el) => el.offsetParent);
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
      if (page) openSettings(page);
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
      return goBack();
    case "play":
      return playOrPause();
    case "volume":
      return turnVolume(action.of, action.up);
    default:
      return void attempt(playerHost[action.do]());
  }
}
