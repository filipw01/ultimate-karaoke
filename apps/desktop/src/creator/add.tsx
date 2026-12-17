import type { EngineDownload, StepSettingsChanges, YouTubeVideo } from "@uk/engine-client";
import { For, Match, Show, Switch, createMemo, createSignal, flush, onSettled } from "solid-js";
import { attempt, tip } from "../app-state";
import { type AudioFile, type SongRow, commands, tauriEvents } from "../bindings";
import { minutes } from "../format";
import { rows, sourceLabel } from "../library/state";
import { language, t } from "../texts";
import { Dropdown, Toggle } from "../ui/controls";
import { Dialog } from "../ui/dialog";
import { Icon } from "../ui/icon";
import { ask, ensureEngine, reasonFor } from "./engine";
import { type StepValues, linksIn, withWhisper } from "./jobs";
import { isSongLanguage } from "./languages";
import { Downloads, sizeOf } from "./downloads";
import { agree, withOffer } from "./fetching";
import { LanguageField, StepFields } from "./settings-fields";
import { type Added, type Order, addOpen, folders, inside, openAdd, queueSongs, rememberLanguage, remembered } from "./state";

type Entry =
  | { id: number; kind: "file"; path: string; name: string }
  | { id: number; kind: "link"; url: string; artist: string; title: string; state: "reading" | "ready" | "failed"; error?: string }
  | { id: number; kind: "song"; song: SongRow };

const PLAIN_STEPS = ["separate", "lyrics", "pitch", "align", "notes"] as const;
/** More library songs than these are found by typing more. */
const MOST_HITS = 5;

let lastId = 0;

/** The one way songs come in: files, YouTube, or songs of the library once more. */
export function AddSongs() {
  const [entries, setEntries] = createSignal<readonly Entry[]>([]);
  const [text, setText] = createSignal("");
  const [found, setFound] = createSignal<readonly YouTubeVideo[] | undefined>(undefined);
  const [searching, setSearching] = createSignal(false);
  const [songLanguage, setSongLanguage] = createSignal(startLanguage());
  const [secondLanguage, setSecondLanguage] = createSignal("");
  const [folder, setFolder] = createSignal(folders()[0]?.path ?? "");
  const [settings, setSettings] = createSignal<StepSettingsChanges>({});
  const [replaceDone, setReplaceDone] = createSignal(false);
  const [toGet, setToGet] = createSignal<readonly EngineDownload[]>([]);
  const close = () => openAdd(undefined);

  const change = (id: number, change: object) => setEntries((all) => all.map((e) => (e.id === id ? ({ ...e, ...change } as Entry) : e)));

  function add(songs: readonly Added[]) {
    for (const song of songs) {
      const there = entries().some((e) =>
        (e.kind === "file" && song.kind === "file" && e.path === song.path) ||
        (e.kind === "link" && song.kind === "link" && e.url === song.url) ||
        (e.kind === "song" && song.kind === "song" && e.song.id === song.song.id));
      if (there) continue;
      const id = ++lastId;
      setEntries((all) => [...all, song.kind === "link" ? { ...song, id, artist: "", title: "", state: "reading" } : { ...song, id }]);
      flush();
      if (song.kind === "link") void readNames(id, song.url);
    }
  }

  async function readNames(id: number, url: string) {
    const engine = await ensureEngine();
    try {
      const { artist, title } = await withOffer(engine!, (engine) => engine.inspectYouTube(url));
      change(id, { artist, title, state: "ready" });
    } catch (error) {
      change(id, { state: "failed", error: reasonFor(error) });
    }
  }

  const addFiles = (files: readonly AudioFile[] | undefined) => files && add(files.map((file) => ({ kind: "file", ...file })));

  onSettled(() => {
    add(addOpen() ?? []);
    void ask((engine) => engine.getSongSettings()).then((now) => now && folders().some((f) => f.path === now.folder) && setFolder(now.folder));
    const drop = tauriEvents.dragDrop.listen(({ payload }) => void attempt(commands.findAudio(payload.paths)).then(addFiles));
    return () => void drop.then((stop) => stop());
  });

  const onText = (value: string) => {
    const links = linksIn(value);
    setText(links.length ? "" : value);
    if (!links.length) return;
    flush();
    add(links.map((url) => ({ kind: "link", url })));
  };

  const search = async () => {
    const words = text().trim();
    if (!words || searching()) return;
    setSearching(true);
    const answer = await ask((engine) => engine.searchYouTube(words));
    setSearching(false);
    if (answer && text().trim() === words) setFound(answer.results);
  };

  const hits = createMemo(() => {
    const words = text().trim().toLowerCase().split(/\s+/);
    if (text().trim().length < 2) return [];
    const hits: SongRow[] = [];
    for (const song of rows()) {
      const name = `${song.artist} ${song.title}`.toLowerCase();
      if (song.chart && words.every((word) => name.includes(word)) && hits.push(song) === MOST_HITS) break;
    }
    return hits;
  });

  const songs = createMemo(() => entries().filter((e) => e.kind === "song"));
  const finished = createMemo(() => songs().some((e) => !e.song.isDraft));
  const hasNew = () => entries().some((e) => e.kind !== "song");
  const ready = () =>
    entries().length > 0 && (!hasNew() || folder() !== "") && (!finished() || replaceDone()) &&
    entries().every((e) => e.kind !== "link" || (e.artist.trim() !== "" && e.title.trim() !== ""));

  const queueAll = () => {
    const orders = entries().map((e): Order => (e.kind === "link" ? { ...e, artist: e.artist.trim(), title: e.title.trim() } : e));
    const second = secondLanguage();
    const all = second && second !== songLanguage() ? { ...settings(), lyrics: { ...settings().lyrics, language2: second } } : settings();
    if (hasNew()) void rememberLanguage(songLanguage());
    agree(toGet());
    void queueSongs(orders, { language: songLanguage(), folder: folder(), settings: all, replaceDone: replaceDone() });
    close();
  };

  return (
    <Dialog class="add-songs" title={t("add.title")} close={close}>
      <div class="body">
        <div class="drop">
          <Icon name="note" />
          <span>{t("add.drop")}</span>
          <button type="button" class="button" onClick={() => void attempt(commands.chooseAudio(t("add.choose_files"), false)).then(addFiles)}>
            {t("add.choose_files")}
          </button>
          <button type="button" class="button" onClick={() => void attempt(commands.chooseAudio(t("add.choose_folder"), true)).then(addFiles)}>
            {t("add.choose_folder")}
          </button>
        </div>

        <div class="setting">
          <input
            class="text wide"
            placeholder={t("add.search_or_paste")}
            spellcheck={false}
            value={text()}
            onInput={(event) => onText(event.currentTarget.value)}
            onKeyDown={(event) => {
              if (event.key !== "Enter" || event.isComposing) return;
              event.preventDefault();
              void search();
            }}
          />
          <button type="button" class="button" disabled={!text().trim() || searching()} onClick={() => void search()}>
            <Icon name="youtube" class="md" />
            {t(searching() ? "add.searching" : "add.search_youtube")}
          </button>
        </div>
        <Show when={hits().length}>
          <span class="label">{t("add.in_library")}</span>
          <div class="hits">
            <For each={hits()} keyed={(song) => song.id}>
              {(song) => (
                <button type="button" onClick={() => add([{ kind: "song", song: song() }])}>
                  <Icon name="refresh" class="md" />
                  <span class="ellipsis">{song().artist} – {song().title}</span>
                  <span class="muted small">{sourceLabel(song())}</span>
                </button>
              )}
            </For>
          </div>
        </Show>
        <Show when={found()}>
          {(videos) => (
            <>
              <span class="label">YouTube</span>
              <Show when={videos().length} fallback={<p class="muted">{t("add.nothing_found")}</p>}>
                <div class="hits videos">
                  <For each={videos()} keyed={(video) => video.url}>
                    {(video) => (
                      <button type="button" onClick={() => add([{ kind: "link", url: linksIn(video().url)[0] ?? video().url }])}>
                        <img src={video().thumbnail} alt="" loading="lazy" />
                        <span class="two-lines">
                          <span class="ellipsis">{video().title}</span>
                          <span class="muted small ellipsis">{video().channel}</span>
                        </span>
                        <span class="muted small">{video().duration === null ? "" : minutes(video().duration!)}</span>
                        <Icon name="add" class="md" />
                      </button>
                    )}
                  </For>
                </div>
              </Show>
            </>
          )}
        </Show>

        <Show when={entries().length}>
          <span class="label">{t("add.chosen", entries().length)}</span>
          <div class="entries">
            <For each={entries()} keyed={(entry) => entry.id}>
              {(entry) => (
                <div class="entry">
                  <Switch>
                    <Match when={asFile(entry())}>
                      {(file) => (
                        <>
                          <Icon name="note" class="md" />
                          <span class="ellipsis" title={file().path}>{file().name}</span>
                        </>
                      )}
                    </Match>
                    <Match when={asSong(entry())}>
                      {(again) => (
                        <>
                          <Icon name="refresh" class="md" />
                          <span class="ellipsis">{again().song.artist} – {again().song.title}</span>
                        </>
                      )}
                    </Match>
                    <Match when={asLink(entry())}>
                      {(link) => (
                        <>
                          <Icon name="youtube" class="md" />
                          <Show when={link().state !== "reading"} fallback={<span class="muted ellipsis">{t("add.reading", link().url)}</span>}>
                            <input class="text" aria-label={t("column.artist")} placeholder={t("column.artist")} value={link().artist}
                              onInput={(event) => change(link().id, { artist: event.currentTarget.value })} />
                            <input class="text" aria-label={t("column.title")} placeholder={t("column.title")} value={link().title}
                              title={link().error} onInput={(event) => change(link().id, { title: event.currentTarget.value })} />
                          </Show>
                        </>
                      )}
                    </Match>
                  </Switch>
                  <button type="button" class="icon-button" title={tip(t("queue.remove"))} aria-label={t("queue.remove")}
                    onClick={() => setEntries((all) => all.filter((other) => other.id !== entry().id))}>
                    <Icon name="close" class="md" />
                  </button>
                </div>
              )}
            </For>
          </div>
        </Show>

        <Show when={hasNew() || !entries().length}>
          <LanguageField label="add.language" value={songLanguage()} change={setSongLanguage} />
          <div class="setting">
            <span>{t("add.folder")}</span>
            <Show when={folders().length} fallback={<span class="bad">{t("add.no_folder")}</span>}>
              <Dropdown width="280px" options={folders().map((f) => ({ value: f.path!, label: f.label }))} value={folder()} tip={folder()} change={setFolder} />
            </Show>
          </div>
        </Show>
        <Show when={finished()}>
          <div class="setting">
            <span>{t("add.replace_done")}</span>
            <Toggle label={t("add.replace_done")} on={replaceDone()} change={setReplaceDone} />
          </div>
        </Show>
        <Downloads languages={[[songLanguage(), secondLanguage()]]} settings={withWhisper(settings(), undefined) as StepValues} link={entries().some((entry) => entry.kind === "link")}
          found={setToGet} />
        <details>
          <summary>{t("add.advanced")}</summary>
          <LanguageField label="add.second_language" value={secondLanguage()} change={setSecondLanguage} none />
          <StepFields steps={PLAIN_STEPS} changes={settings()} change={setSettings} withText={false} />
        </details>
      </div>
      <div class="foot">
        <button type="button" class="button" onClick={close}>{t("window.cancel")}</button>
        <button type="button" class="button go" data-do="queue" disabled={!ready()} onClick={queueAll}>
          {toGet().length ? t("set.accept_queue", sizeOf(toGet())) : t("add.queue_n", entries().length)}
        </button>
      </div>
    </Dialog>
  );
}

const asFile = (entry: Entry) => (entry.kind === "file" ? entry : undefined);
const asSong = (entry: Entry) => (entry.kind === "song" ? entry : undefined);
const asLink = (entry: Entry) => (entry.kind === "link" ? entry : undefined);

/** The one chosen last, else the interface's. */
function startLanguage() {
  const code = remembered().language ?? language().split("-")[0]!;
  return isSongLanguage(code) ? code : "en";
}

/** Library songs that can be made again: those with a chart in a folder. */
export const canRegenerate = (song: SongRow | undefined) =>
  !!song?.chart && folders().some((f) => f.id === song.sourceId && inside(f.path!, song.chart!) !== undefined);
