/**
 * The TV when no song runs (docs/ui/tv-start.html, tv-microphones.html): the start of the evening with the code to scan,
 * and between the songs what comes next and after it. Enter starts the next song.
 */
import { For, Show, createEffect } from "solid-js";
import { setView, tip } from "../app-state";
import { pictureOf } from "../library/picture";
import { result, rows } from "../library/state";
import { music, party, playerColor } from "../party/state";
import { songbook } from "../sound/songbook";
import { t } from "../texts";
import { Icon } from "../ui/icon";
import { type Next, isStart, later, singerDifficulty, singerName, startsWhenLoaded, upNext } from "./next";

type Squares = readonly (readonly boolean[])[];

/** Black on white, one canvas pixel per square, scaled without smoothing. */
function Code(props: { qr: Squares; name: string; class: string }) {
  let canvas!: HTMLCanvasElement;
  createEffect(
    () => props.qr,
    (qr) => {
      canvas.width = canvas.height = qr.length;
      const ctx = canvas.getContext("2d")!;
      ctx.fillStyle = "#fff";
      ctx.fillRect(0, 0, qr.length, qr.length);
      ctx.fillStyle = "#000";
      qr.forEach((row, y) => row.forEach((isDark, x) => isDark && ctx.fillRect(x, y, 1, 1)));
    },
  );
  return <canvas class={props.class} role="img" aria-label={props.name} ref={(element) => (canvas = element)} />;
}

/** The address without "http://", as people type it. */
const address = () => songbook()?.url?.replace(/^https?:\/\//, "");

export function Tv() {
  return (
    <div class="tv">
      <Show when={isStart()} fallback={<Between />}>
        <Start />
      </Show>
      <button type="button" class="tv-gear" data-do="settings" aria-label={t("tv.row_settings")} title={tip(t("tv.row_settings"))} onClick={() => setView("settings")}>
        <Icon name="settings" />
      </button>
    </div>
  );
}

function Start() {
  const songs = () => result()?.total ?? rows().length;
  return (
    <section class="tv-start">
      <div class="tv-start-words">
        <p class="tv-kicker">{t("tv.brand")}</p>
        <Show
          when={songbook()?.qr && address()}
          fallback={
            <>
              <h1>{t("tv.phones_off")}</h1>
              <p class="tv-lead">{t("tv.phones_off_detail")}</p>
            </>
          }
        >
          {(at) => (
            <>
              <h1>{t("tv.scan_to_sing")}</h1>
              <p class="tv-lead">{t("tv.or_open", at())}</p>
            </>
          )}
        </Show>
        <Sofa />
      </div>
      <Show when={songbook()?.qr}>{(qr) => <Code qr={qr()} name={songbook()?.url ?? ""} class="tv-code" />}</Show>
      <footer class="tv-foot">
        <span>
          <Show when={music()?.song}>{(song) => <>♪ {song().artist} – {song().title}</>}</Show>
        </span>
        <span>{t("tv.songs_ready", songs())}</span>
      </footer>
    </section>
  );
}

/** Today's players who are set up: the names the queue will show. */
function Sofa() {
  const named = () => party().players.filter((player) => player.active);
  return (
    <Show when={named().length > 0}>
      <p class="tv-kicker tv-sofa-title">{t("tv.on_the_sofa")}</p>
      <div class="tv-chips">
        <For each={named()}>
          {(player) => (
            <span class="tv-chip">
              <span class="tv-dot" style={{ background: playerColor(player.id) }} />
              {singerName(player.id)}
            </span>
          )}
        </For>
      </div>
    </Show>
  );
}

function Between() {
  return (
    <section class="tv-between">
      {/* The next song's video comes here, below the page */}
      <div class="tv-video" />
      <div class="tv-next">
        <p class="tv-kicker">{t("tv.up_next")}</p>
        <Show when={upNext()} fallback={<Loading />}>
          {(next) => <NextSong next={next()} />}
        </Show>
      </div>
      <aside class="tv-then">
        <Show when={later().length > 0}>
          <p class="tv-kicker">{t("tv.then")}</p>
          <ol>
            <For each={later().slice(0, 5)}>
              {(entry) => (
                <li>
                  <img class="tv-thumb" src={pictureOf(entry.song.id)} alt="" />
                  <span class="tv-then-song">
                    <strong>{entry.song.title}</strong>
                    <small>{entry.song.artist}</small>
                  </span>
                  <span class="tv-then-who">
                    <For each={entry.singers}>
                      {(singer) => <span style={{ color: playerColor(singer.playerId) }}>{singerName(singer.playerId)}</span>}
                    </For>
                  </span>
                </li>
              )}
            </For>
          </ol>
        </Show>
        <Show when={songbook()?.qr}>
          {(qr) => (
            <div class="tv-add">
              <Code qr={qr()} name={songbook()?.url ?? ""} class="tv-code-small" />
              <span>
                <strong>{t("tv.add_yours")}</strong>
                <small>{t("tv.add_yours_detail")}</small>
              </span>
            </div>
          )}
        </Show>
      </aside>
    </section>
  );
}

function Loading() {
  return (
    <Show when={party().stage.loading}>
      {(loading) => (
        <>
          <h1 class="tv-title">{loading().title}</h1>
          <p class="tv-lead">{loading().artist}</p>
          <p class="tv-start-pill">{t("tv.loading")}</p>
        </>
      )}
    </Show>
  );
}

function NextSong(props: { next: Next }) {
  const song = () => props.next.song;
  return (
    <>
      <div class="tv-song">
        <div class="tv-cover">
          <span>{song().title}</span>
          <img src={pictureOf(song().id)} alt="" />
        </div>
        <div>
          <h1 class="tv-title">{song().title}</h1>
          <p class="tv-lead">
            {song().artist}
            <Show when={song().isDuet}> · {t("tv.duet")}</Show>
          </p>
        </div>
      </div>
      <div class="tv-singers">
        <For each={props.next.singers}>
          {(singer) => (
            <div class="tv-singer" style={{ "--singer": playerColor(singer.playerId) }}>
              <strong>{singerName(singer.playerId)}</strong>
              <small>{singerDifficulty(singer.playerId)}</small>
            </div>
          )}
        </For>
      </div>
      <p class="tv-start-pill" data-starting={startsWhenLoaded() || !!party().stage.loading ? "true" : "false"}>
        {party().stage.loading ? t("tv.loading") : t("tv.start_hint")}
      </p>
    </>
  );
}
