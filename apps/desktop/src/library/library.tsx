import { For, Match, Show, Switch, createSignal } from "solid-js";
import { SessionPill } from "@uk/dj-panels";
import { page, setPanel, setShortcutsOpen, tip } from "../app-state";
import { sessions } from "../party/sessions";
import { ctrl } from "../panels/shortcuts";
import { addFolder } from "../panels/sources";
import { TextsProgress } from "../panels/usdb";
import { type TextKey, number, t } from "../texts";
import { Dropdown } from "../ui/controls";
import { Icon } from "../ui/icon";
import type { LibraryQuery, RatingFilter, SearchScope } from "../bindings";
import { NO_FILTERS, hasFilters, listOptions, ratingOptions, sourceIdsOf, sourceOptions, tagOptions } from "./filters";
import { changeQuery, pendingRows, query, result, rowCount, scanning, select, songAt, sources } from "./state";
import { SongTable } from "./table";

export const SEARCH_ID = "search";

/** In only one of them, or in both. */
const SEARCH_HINTS: Record<SearchScope, TextKey> = { All: "library.search_title_artist", Artist: "library.search_artist", Title: "library.search_title" };

/** Search and filters, in the top bar. */
export function LibraryBar() {
  const filters = () => result()?.filters;
  // The chosen entry of the source filter; the query has only its source ids
  const [source, setSource] = createSignal("");
  const sourceShown = () => (query().sourceIds === null ? "" : source());

  const set = (change: Partial<LibraryQuery>) => void changeQuery(change);
  const onSearchKey = (event: KeyboardEvent & { currentTarget: HTMLInputElement }) => {
    if (event.isComposing || event.keyCode === 229) return;
    if (event.key === "ArrowDown" || event.key === "Enter") {
      event.preventDefault();
      event.stopPropagation();
      const field = event.currentTarget;
      // The answer to the last letter may be on its way
      void changeQuery({}).then(() => {
        select(songAt(0)?.id);
        field.blur();
      });
    } else if (event.key === "Escape") {
      event.stopPropagation();
      if (query().search) set({ search: "" });
      else event.currentTarget.blur();
    }
  };

  return (
    <>
      <div class="search">
        <input
          id={SEARCH_ID}
          class="text"
          placeholder={t(SEARCH_HINTS[query().searchIn])}
          title={tip(`${t("library.search_tip")} (/ · ${ctrl("F")})`)}
          spellcheck={false}
          autocomplete="off"
          value={query().search}
          onInput={(event) => set({ search: event.currentTarget.value })}
          onKeyDown={onSearchKey}
        />
        <Show when={query().search}>
          <button type="button" class="icon-button" title={tip(t("library.clear_search"))} onClick={() => set({ search: "" })}>
            <Icon name="close" class="md" />
          </button>
        </Show>
        <div class="scopes">
          <For each={["Artist", "Title"] as const}>
            {(scope) => (
              <button
                type="button"
                class="icon-button"
                aria-pressed={query().searchIn === scope ? "true" : "false"}
                aria-label={t(SEARCH_HINTS[scope])}
                title={tip(t(SEARCH_HINTS[scope]))}
                // The typing goes on in the field
                onPointerDown={(event) => event.preventDefault()}
                onClick={() => {
                  set({ searchIn: query().searchIn === scope ? "All" : scope });
                  document.getElementById(SEARCH_ID)?.focus();
                }}
              >
                <Icon name={scope === "Artist" ? "artist" : "title"} class="sm" />
              </button>
            )}
          </For>
        </div>
      </div>
      <Show when={filters()}>
        {(filters) => (
          <>
            <Dropdown
              isFilter
              width="132px"
              options={ratingOptions(filters(), t)}
              value={query().rating ?? ""}
              tip={t("library.popularity_usdb_100_499")}
              change={(value) => set({ rating: (value || null) as RatingFilter | null })}
            />
            <Dropdown
              isFilter
              width="132px"
              options={listOptions(t("library.filter_language"), filters().languageTotal, filters().languages)}
              value={query().language ?? ""}
              tip={t("library.language")}
              change={(value) => set({ language: value || null })}
            />
            <Dropdown
              isFilter
              width="132px"
              options={listOptions(t("library.filter_genre"), filters().genreTotal, filters().genres)}
              value={query().genre ?? ""}
              tip={t("library.genre")}
              change={(value) => set({ genre: value || null })}
            />
            <Show when={filters().tags.length > 0 || query().tag}>
              <Dropdown
                isFilter
                width="120px"
                options={tagOptions(filters(), t)}
                value={query().tag ?? ""}
                tip={t("library.tags_filter_tip")}
                change={(value) => set({ tag: value || null })}
              />
            </Show>
            <Dropdown
              isFilter
              width="148px"
              options={sourceOptions(filters(), sources(), t)}
              value={sourceShown()}
              tip={t("library.song_source")}
              change={(value) => {
                setSource(value);
                set({ sourceIds: sourceIdsOf(value, sources()) });
              }}
            />
          </>
        )}
      </Show>
      <button
        type="button"
        class="icon-button"
        disabled={!hasFilters(query())}
        title={tip(t("library.clear_search_filters_rating"))}
        onClick={() => set(NO_FILTERS)}
      >
        <Icon name="filterOff" class="md" />
      </button>
    </>
  );
}

export function Library() {
  return (
    <div class="library">
      <div style={{ position: "relative", display: "grid", "min-height": 0 }}>
        <SongTable />
        <Show when={result() && rowCount() === 0}>
          <div class="empty">
            <Switch fallback={<p>{t("app.no_match")}</p>}>
              <Match when={scanning()}>{(scan) => <p>{t("sources.scanning", scan().songs, scan().files)}</p>}</Match>
              <Match when={sources().length === 0}>
                <p>{t("library.no_songs_yet_add")}</p>
                <button type="button" class="button go" onClick={() => void addFolder()}>
                  <Icon name="addFolder" class="md" />
                  {t("sources.add_folder")}
                </button>
              </Match>
            </Switch>
          </div>
        </Show>
      </div>
      <div class="status-bar">
        <span class="muted">
          {number(rowCount())} / {number((result()?.total ?? 0) + pendingRows().length)}
          {t("library.songs")}
        </span>
        <Show when={scanning()}>{(scan) => <span class="muted">{t("sources.scanning", scan().songs, scan().files)}</span>}</Show>
        <TextsProgress />
        <Show when={sessions()?.open}>{(open) => <SessionPill page={page} session={open()} openPanel={() => setPanel("Sessions")} />}</Show>
        <button type="button" class="button plain" onClick={() => setShortcutsOpen(true)}>
          <Icon name="keyboard" class="md" />
          {t("shortcuts.button")}
        </button>
      </div>
    </div>
  );
}
