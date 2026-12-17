import { For, Show, createSignal } from "solid-js";
import { attempt, say, setPanel, tip } from "../app-state";
import { type TextsMode, type TextsMoved, commands } from "../bindings";
import { usdb } from "../party/state";
import { type TextKey, t } from "../texts";
import { Toggle } from "../ui/controls";
import { Icon } from "../ui/icon";

/** USDB as a source: the login, the song list, and the song texts kept on this computer. */
export function UsdbCard() {
  const [username, setUsername] = createSignal("");
  const [password, setPassword] = createSignal("");
  const [connecting, setConnecting] = createSignal(false);
  const connect = async () => {
    setConnecting(true);
    const isRight = await attempt(commands.connectUsdb(username(), password()));
    setConnecting(false);
    if (isRight) setPassword("");
  };
  return (
    <Show when={usdb()}>
      {(state) => (
        <section class="card usdb-card">
          <div class="setting">
            <strong>USDB</strong>
            <Show when={state().hasLogin}>
              <Toggle label="USDB" on={state().enabled} tip={tip(t("sources.off_usdb_songs_are"))} change={(on) => void attempt(commands.setUsdbEnabled(on))} />
            </Show>
          </div>
          <Show when={state().hasLogin} fallback={<p class="small muted">{t("sources.usdb_animux_de_27")}</p>}>
            <span class="small muted">{t("sources.usdb_count", state().songs)}</span>
          </Show>
          <p class={["small", { muted: state().online || !state().hasLogin }]} data-usdb-status="">{state().status}</p>
          <Show
            when={state().hasLogin}
            fallback={(
              <form
                class="login"
                onSubmit={(event) => {
                  event.preventDefault();
                  void connect();
                }}
              >
                <input class="text" name="username" autocomplete="off" spellcheck={false} placeholder={t("sources.username")} aria-label={t("sources.username")}
                  value={username()} onInput={(event) => setUsername(event.currentTarget.value)} />
                <input class="text" name="password" type="password" autocomplete="off" placeholder={t("sources.password")} aria-label={t("sources.password")}
                  value={password()} onInput={(event) => setPassword(event.currentTarget.value)} />
                <button type="submit" class="button go" disabled={connecting() || !username().trim() || !password()}>
                  {connecting() ? t("usdb.connecting") : t("sources.connect")}
                </button>
              </form>
            )}
          >
            <div class="setting">
              <Show
                when={!state().syncing}
                fallback={(
                  <button type="button" class="button stop" data-do="stop-sync" onClick={() => void attempt(commands.stopUsdbSync())}>
                    <Icon name="stop" class="md" />
                    {t("sources.stop_sync")}
                  </button>
                )}
              >
                <button type="button" class="button" data-do="sync" title={tip(t("sources.fetch_songs_added_changed"))} onClick={() => void attempt(commands.syncUsdb(false))}>
                  <Icon name="sync" class="md" />
                  {t("sources.sync")}
                </button>
              </Show>
              <span class="row-of-buttons">
                <button type="button" class="icon-button" data-do="full-sync" disabled={state().syncing} title={tip(t("sources.download_whole_catalog_again"))}
                  aria-label={t("sources.download_whole_catalog_again")} onClick={() => void attempt(commands.syncUsdb(true))}>
                  <Icon name="refresh" class="md" />
                </button>
                <button type="button" class="icon-button" data-do="disconnect" disabled={state().syncing} title={tip(t("sources.disconnect_remove_usdb_songs"))}
                  aria-label={t("sources.disconnect_remove_usdb_songs")} onClick={() => void attempt(commands.disconnectUsdb())}>
                  <Icon name="logout" class="md" />
                </button>
              </span>
            </div>
            <SongTexts />
          </Show>
        </section>
      )}
    </Show>
  );
}

const MODES: { mode: TextsMode; label: TextKey; about: TextKey; size?: TextKey }[] = [
  { mode: "Loaded", label: "sources.only_songs_i_load", about: "sources.each_song_s_text" },
  { mode: "Favourites", label: "sources.also_all_favourites", about: "sources.downloads_texts_your_favourite" },
  { mode: "All", label: "sources.all_usdb_songs", about: "sources.downloads_every_song_text", size: "sources.200_mb_about_12" },
];

export function timeLeft(minutes: number): string {
  return minutes < 90 ? t("time.minutes", Math.max(1, Math.round(minutes))) : t("time.hours", minutes / 60);
}

function SongTexts() {
  const texts = () => usdb()!.texts;
  const told = (moved: TextsMoved | null | undefined) => {
    if (moved) say("Success", t("sources.texts_moved"), t("sources.texts_moved_detail", moved.files, moved.folder));
  };
  const how = () => {
    if (texts().paused) return t("sources.paused");
    return texts().active ? t("sources.time_left", timeLeft(texts().minutesLeft)) : t("sources.waiting_usdb");
  };
  return (
    <div class="song-texts">
      <span class="label">{t("sources.keep_song_texts_computer")}</span>
      <div role="radiogroup" aria-label={t("sources.keep_song_texts_computer")}>
        <For each={MODES}>
          {({ mode, label, about, size }) => (
            <label class="radio" title={tip(t(about))}>
              <input type="radio" name="texts" value={mode} checked={texts().mode === mode} onChange={() => void attempt(commands.setTextsMode(mode))} />
              <span>
                {t(label)}
                <Show when={size}>{(size) => <span class="small muted"> {t(size())}</span>}</Show>
              </span>
            </label>
          )}
        </For>
      </div>
      <Show when={texts().target > 0 && !texts().complete}>
        <div class="setting">
          <span class="progress"><span style={{ width: `${(100 * texts().done) / texts().target}%` }} /></span>
          <button type="button" class="icon-button" data-do="pause-texts" title={tip(t(texts().paused ? "sources.resume_download" : "sources.pause_download"))}
            aria-label={t(texts().paused ? "sources.resume_download" : "sources.pause_download")} onClick={() => void attempt(commands.pauseTexts(!texts().paused))}>
            <Icon name={texts().paused ? "play" : "pause"} class="md" />
          </button>
        </div>
        <span class="small muted">{t("sources.texts_progress", texts().done, texts().target, texts().percent, how())}</span>
      </Show>
      <div class="setting">
        <span class="small muted">{t("sources.texts_on_disk", texts().onDisk)}</span>
        <span class="row-of-buttons">
          <Show when={!texts().isOwnFolder}>
            <button type="button" class="icon-button" title={tip(t("sources.back_app_s_own"))} aria-label={t("sources.back_app_s_own")}
              onClick={() => void attempt(commands.resetTextsFolder()).then(told)}>
              <Icon name="home" class="md" />
            </button>
          </Show>
          <button type="button" class="icon-button" title={tip(t("sources.choose_another_folder_song"))} aria-label={t("sources.choose_another_folder_song")}
            onClick={() => void attempt(commands.chooseTextsFolder(t("sources.texts_folder_title"))).then(told)}>
            <Icon name="addFolder" class="md" />
          </button>
          <button type="button" class="icon-button" title={tip(t("app.show_in_folder"))} aria-label={t("app.show_in_folder")} onClick={() => void attempt(commands.openTextsFolder())}>
            <Icon name="folder" class="md" />
          </button>
        </span>
      </div>
      <div class="small muted path ellipsis" title={texts().folder}><bdi>{texts().folder}</bdi></div>
    </div>
  );
}

/** Below the library while song texts are on their way. */
export function TextsProgress() {
  const texts = () => usdb()?.texts;
  const shown = () => texts() && usdb()!.hasLogin && texts()!.target > 0 && !texts()!.complete;
  const suffix = () => (texts()!.paused ? t("library.texts_paused_suffix") : texts()!.active ? "" : t("library.texts_waiting_suffix"));
  const about = () => {
    if (texts()!.paused) return t("library.texts_tip_paused");
    return texts()!.active ? t("library.texts_tip_active", timeLeft(texts()!.minutesLeft)) : t("library.texts_tip_waiting");
  };
  return (
    <Show when={shown()}>
      <button type="button" class="muted" title={tip(about())} onClick={() => setPanel("Sources")}>
        {t("library.texts_progress", texts()!.percent, texts()!.done, texts()!.target)}
        {suffix()}
      </button>
    </Show>
  );
}

