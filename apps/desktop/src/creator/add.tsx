import type { EngineDownload, StepSettingsChanges, YouTubeVideo } from "@uk/engine-client";
import { For, Match, Show, Switch, createMemo, createSignal, flush, onSettled } from "solid-js";
import { attempt, tip } from "../app-state";
import { type AudioFile, type SongRow, commands, tauriEvents } from "../bindings";
import { rows, sourceLabel } from "../library/state";
import { t } from "../texts";
import { Dropdown, Toggle } from "../ui/controls";
import { Dialog } from "../ui/dialog";
import { FolderButton } from "./folder-button";
import { Icon } from "../ui/icon";
import { ask, ensureEngine, reasonFor } from "./engine";
import { type StepValues, linksIn, withWhisper } from "./jobs";
import { Downloads, sizeOf } from "./downloads";
import { agree, withOffer } from "./fetching";
import { Videos, YouTubeWaiting, search as searchYouTube, startOwnFiles } from "./panels";
import { LanguageField, StepFields } from "./settings-fields";
import { type Added, type Order, addOpen, folders, inside, openAdd, queueSongs, rememberLanguage, startLanguage, wordsToFind } from "./state";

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
  const [text, setText] = createSignal(wordsToFind());
  const [found, setFound] = createSignal<readonly YouTubeVideo[] | undefined>(undefined);
  const [searching, setSearching] = createSignal(false);
  const [problem, setProblem] = createSignal<string | undefined>(undefined);
  const [songLanguage, setSongLanguage] = createSignal(startLanguage());
  const [secondLanguage, setSecondLanguage] = createSignal("");
  const [chosenFolder, setFolder] = createSignal<string | undefined>(undefined);
  /** The first one also when it came while this was open. */
  const folder = () => chosenFolder() ?? folders()[0]?.path ?? "";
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
    setProblem(undefined);
    const answer = await searchYouTube(words);
    setSearching(false);
    if (!answer || text().trim() !== words) return;
    if ("problem" in answer) setProblem(answer.problem);
    else setFound(answer.videos);
  };

  const linkTo = (video: YouTubeVideo) => linksIn(video.url)[0] ?? video.url;
  const isTaken = (video: YouTubeVideo) => entries().some((e) => e.kind === "link" && e.url === linkTo(video));
  const isLooking = () => searching() || found() !== undefined || hits().length > 0;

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
    <Dialog class="ukc-dialog add-songs" title={t("add.title")} keep={entries().length > 0} close={close}>
      <div class="body">
        <div class="find">
          <div class="setting ukc-find">
            <Icon name="search" />
            <input
              class="text wide"
              placeholder={t("add.search_or_paste")}
              aria-label={t("add.search_or_paste")}
              data-do="find"
              autofocus
              spellcheck={false}
              value={text()}
              onInput={(event) => onText(event.currentTarget.value)}
              onKeyDown={(event) => {
                if (event.key !== "Enter" || event.isComposing) return;
                event.preventDefault();
                void search();
              }}
            />
            <button type="button" class="button on" disabled={!text().trim() || searching()} onClick={() => void search()}>
              {t(searching() ? "add.searching" : "add.search_youtube")}
            </button>
          </div>
          <Show when={problem()}>{(why) => <p class="bad" role="alert">{why()}</p>}</Show>
          <Show when={isLooking()}>
            <div class="results">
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
              <Show when={searching() || found()}><span class="label">YouTube</span></Show>
              <Show when={searching()}><YouTubeWaiting text={t("add.searching")} /></Show>
              <Show when={!searching() && found()}>
                {(videos) => <Videos videos={videos()} isTaken={isTaken} choose={(video) => add([{ kind: "link", url: linkTo(video) }])} />}
              </Show>
            </div>
          </Show>
          <div class={["drop", { slim: isLooking() }]}>
            <Icon name="note" />
            <span class="two-lines">
              <b>{t("add.drop")}</b>
              <Show when={!isLooking()}><span class="small muted">{t("add.files_about")}</span></Show>
            </span>
            <span class="ways">
              <button type="button" class="button" onClick={() => void attempt(commands.chooseAudio(t("add.choose_files"), false)).then(addFiles)}>
                {t("add.choose_files")}
              </button>
              <button type="button" class="button" onClick={() => void attempt(commands.chooseAudio(t("add.choose_folder"), true)).then(addFiles)}>
                {t("add.choose_folder")}
              </button>
            </span>
          </div>
          <button type="button" class="other-way small" data-do="own-files" title={tip(t("create.start_about"))} onClick={() => (close(), startOwnFiles())}>
            {t("add.own_files")}
          </button>
        </div>

        <div class="chosen">
          <span class="label">{t("add.chosen", entries().length)}</span>
          <Show
            when={entries().length}
            fallback={<div class="nothing"><b>{t("add.empty")}</b><span class="small muted">{t("add.empty_about")}</span></div>}
          >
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
                            <Show when={link().state !== "reading"} fallback={<span class="muted ellipsis" role="status">{t("add.reading", link().url)}</span>}>
                              <span class="names-of">
                                <label>
                                  <span class="label">{t("column.artist")}</span>
                                  <input class="text" value={link().artist} onInput={(event) => change(link().id, { artist: event.currentTarget.value })} />
                                </label>
                                <label>
                                  <span class="label">{t("column.title")}</span>
                                  <input class="text" value={link().title} onInput={(event) => change(link().id, { title: event.currentTarget.value })} />
                                </label>
                                <Show when={link().error}>{(why) => <span class="small bad" role="alert">{why()}</span>}</Show>
                              </span>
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
              <Show when={folders().length} fallback={<FolderButton />}>
                <Dropdown width="var(--field-width, 280px)" options={folders().map((f) => ({ value: f.path!, label: f.label }))} value={folder()} tip={folder()} change={setFolder} />
              </Show>
            </div>
          </Show>
          <Show when={finished()}>
            <div class="setting">
              <span>{t("add.replace_done")}</span>
              <Toggle label={t("add.replace_done")} on={replaceDone()} change={setReplaceDone} />
            </div>
          </Show>
          <Show when={entries().length}>
            <Downloads languages={[[songLanguage(), secondLanguage()]]} settings={withWhisper(settings(), undefined) as StepValues} link={entries().some((entry) => entry.kind === "link")}
              found={setToGet} />
          </Show>
          <details>
            <summary>{t("add.advanced")}</summary>
            <LanguageField label="add.second_language" value={secondLanguage()} change={setSecondLanguage} none />
            <StepFields steps={PLAIN_STEPS} changes={settings()} change={setSettings} withText={false} withChart={entries().length > 0 && !hasNew()} />
          </details>
        </div>
      </div>
      <div class="ukc-foot">
        <button type="button" class="button" onClick={close}>{t("window.cancel")}</button>
        <button type="button" class="button go" data-do="queue" disabled={!ready()} onClick={queueAll}>
          {entries().length && toGet().length ? t("set.accept_queue", sizeOf(toGet())) : t("add.queue_n", entries().length)}
        </button>
      </div>
    </Dialog>
  );
}

const asFile = (entry: Entry) => (entry.kind === "file" ? entry : undefined);
const asSong = (entry: Entry) => (entry.kind === "song" ? entry : undefined);
const asLink = (entry: Entry) => (entry.kind === "link" ? entry : undefined);

/** Library songs that can be made again: those with a chart in a folder. */
export const canRegenerate = (song: SongRow | undefined) =>
  !!song?.chart && folders().some((f) => f.id === song.sourceId && inside(f.path!, song.chart!) !== undefined);
