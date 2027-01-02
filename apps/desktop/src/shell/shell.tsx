/**
 * What stays while the pages change (docs/ui, rule 1): the ground, the row "Sing · Songs · Singing sessions · Workshop ·
 * Settings", and the foot with the music. They are made once and are there on every screen without a running song, the pause
 * screen too. Between them a page has its place; a page never draws over it. Where the owner's light theme is on, only what
 * the Workshop puts there turns light (rule 23).
 */
import { For, Show, createEffect, createMemo } from "solid-js";
import type { JSX } from "@solidjs/web";
import { type View, tip, view } from "../app-state";
import { askEnd, canEnd } from "../party/sessions";
import { result, rows } from "../library/state";
import { songsReady } from "../format";
import { type TextKey, language, t } from "../texts";
import { MusicLine } from "../tv/music";
import { isStart, upNext } from "../tv/next";
import { waitsWithPicture, picture } from "../tv/picture";
import { remoteUsed } from "../tv/remote";
import { Icon } from "../ui/icon";
import { footEnd, go, held, songRuns } from "./places";

const PLACES: { place: View; label: TextKey }[] = [
  { place: "sing", label: "tv.row_sing" },
  { place: "songs", label: "tv.row_songs" },
  { place: "sessions", label: "panel.Sessions" },
  { place: "workshop", label: "tv.row_workshop" },
  { place: "settings", label: "tv.row_settings" },
];

const chosenPlace = () => document.querySelector<HTMLElement>('.places [aria-current="page"]');

/** `filled`: the page has the whole window, without the row and the foot. */
export function Shell(props: { filled: boolean; children: JSX.Element }) {
  // Whoever chose a place stays on it. A control that went away with its page leaves the focus there too
  createEffect(
    () => [view(), held()] as const,
    () => {
      queueMicrotask(() => {
        const focused = document.activeElement;
        if ((focused === document.body || focused?.closest(".places")) && !songRuns()) chosenPlace()?.focus({ preventScroll: true });
      });
    },
    { defer: true },
  );
  // Under the song nothing keeps the keys
  createEffect(songRuns, (runs) => {
    const focused = document.activeElement;
    if (runs && focused instanceof HTMLElement && focused.closest(".shell")) focused.blur();
  });
  return (
    <div class="shell" data-filled={props.filled ? "true" : undefined}>
      <div class="shell-ground" data-open={view() === "sing" && !held() && !isStart() && waitsWithPicture() && picture() === "Shown" ? "true" : undefined} />
      <Row />
      <main class="place">{props.children}</main>
      <Foot />
    </div>
  );
}

function Row() {
  let row!: HTMLElement;
  /** The arrows go along the row, and Down into the page. Enter is the button's own. */
  const step = (event: KeyboardEvent) => {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const buttons = [...row.querySelectorAll<HTMLElement>("button")];
    const at = buttons.indexOf(document.activeElement as HTMLElement);
    const by = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
    if (!by && event.key !== "ArrowDown") return;
    event.preventDefault();
    event.stopPropagation();
    if (by) buttons[(at + by + buttons.length) % buttons.length]?.focus();
    else intoPage();
  };
  const next = createMemo(() => upNext()?.song.title);
  return (
    <nav class="places" aria-label={t("tv.row_open")} ref={(element) => (row = element)} onKeyDown={step}>
      <For each={PLACES}>
        {(item) => (
          <button
            type="button"
            data-view={item.place}
            aria-current={view() === item.place ? "page" : undefined}
            // Tab stops once in the row, at the place that is shown
            tabindex={view() === item.place ? 0 : -1}
            onClick={(event) => (event.currentTarget.focus({ preventScroll: true }), go(item.place))}
          >
            {t(item.label)}
          </button>
        )}
      </For>
      <Show when={held() ? t("tv.back_to_song") : view() !== "sing" && next() ? t("tv.next_song", next()!) : undefined}>
        {(text) => (
          <button type="button" class="places-next" data-do="to-song" title={tip(text())} onClick={() => go("sing")}>
            <Icon name="play" />
            <span>{text()}</span>
          </button>
        )}
      </Show>
    </nav>
  );
}

/** The first thing of the page that says it is it, or its first control. */
export function intoPage() {
  const usable = [...document.querySelectorAll<HTMLElement>(".place :is(button, input, select, textarea, a[href], [tabindex])")].filter(
    (one) => one.tabIndex >= 0 && !(one as HTMLButtonElement).disabled && one.getClientRects().length > 0,
  );
  (usable.find((one) => one.closest("[data-first]")) ?? usable[0])?.focus();
}

/**
 * Along the bottom: the music, and at its end what the page puts there. On every page the end keeps the room that Sing's
 * buttons take: else a long title of the music would have another length on Sing, and what stands after it would move.
 */
function Foot() {
  return (
    <footer class="foot">
      <MusicLine />
      <Show
        when={view() === "sing"}
        fallback={
          <span class="foot-end">
            <span class="foot-room" aria-hidden="true">
              <SingsEnd />
            </span>
            <span class="foot-page">{footEnd()?.()}</span>
          </span>
        }
      >
        <span class="foot-end">
          <SingsEnd />
        </span>
      </Show>
    </footer>
  );
}

function SingsEnd() {
  const songs = () => result()?.total ?? rows().length;
  /** Between the songs the code to scan stands here, and the row has the sessions and the settings already. */
  const isBetween = () => view() === "sing" && !held() && !isStart();
  /** Between the songs the foot keeps the code's room on every page, so that the music's line has one length on all. */
  const codeHere = () => !held() && !isStart();
  return (
    <>
      <Show when={!held()}>
        <Show when={isStart()}>
          <span class="foot-text">{t(songsReady(songs(), language()), songs())}</span>
        </Show>
        <Show when={canEnd()}>
          {/* Rarely needed: between the songs it shows when somebody uses the remote or the mouse. Tab finds it always */}
          <button type="button" class="pill" data-do="end-evening" data-away={isBetween() && !remoteUsed() ? "true" : undefined} onClick={() => askEnd(true)}>
            {t("session.end")}
          </button>
        </Show>
      </Show>
      {/* Hidden, not gone: the music beside it keeps its length */}
      <span class="foot-own" data-away={isBetween() ? "true" : undefined} data-code={codeHere() ? "true" : undefined}>
        <Show when={!held()}>
          <button type="button" class="pill" data-do="sessions" onClick={() => go("sessions")}>
            <Icon name="leaderboard" /> {t("panel.Sessions")}
          </button>
        </Show>
        <button type="button" class="round" data-do="settings" aria-label={t("tv.row_settings")} title={tip(t("tv.row_settings"))} onClick={() => go("settings")}>
          <Icon name="settings" />
        </button>
      </span>
    </>
  );
}
