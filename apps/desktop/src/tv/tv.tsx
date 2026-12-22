/**
 * The TV when no song runs (docs/ui/tv-start.html, tv-microphones.html): the start of the evening with the code to scan,
 * and between the songs what comes next and after it. Enter starts the next song.
 */
import { For, Show, createEffect } from "solid-js";
import { setPanel, setView, tip } from "../app-state";
import { result, rows } from "../library/state";
import { askEnd, askRemove, canEnd } from "../party/sessions";
import { party, playerColor } from "../party/state";
import { songbook } from "../sound/songbook";
import { language, t } from "../texts";
import { songsReady } from "../format";
import { fitted } from "./fit";
import { MusicLine } from "./music";
import { Icon } from "../ui/icon";
import { picture, waitsWithPicture } from "./picture";
import type { FloorTake_Deserialize as FloorTake } from "../bindings";
import { type Next, isStart, later, micLabel, queuedSingers, singerDifficulty, startsWhenLoaded, upNext, whoName } from "./next";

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
      <Foot />
    </div>
  );
}

/** Along the bottom, whenever no song runs: the music, the end of the evening, where the evenings are kept, and the settings. */
function Foot() {
  const songs = () => result()?.total ?? rows().length;
  return (
    <footer class="tv-foot">
      <MusicLine />
      <span class="tv-foot-end">
        <Show when={isStart()}>
          <span class="tv-foot-songs">{t(songsReady(songs(), language()), songs())}</span>
        </Show>
        <Show when={canEnd()}>
          <button type="button" class="tv-small" data-do="end-evening" onClick={() => askEnd(true)}>
            {t("session.end")}
          </button>
        </Show>
        <button type="button" class="tv-small" data-do="sessions" onClick={() => setPanel("Sessions")}>
          <Icon name="leaderboard" /> {t("panel.Sessions")}
        </button>
      </span>
      <button
        type="button"
        class="tv-gear"
        data-do="settings"
        aria-label={t("tv.row_settings")}
        title={tip(t("tv.row_settings"))}
        onClick={() => setView("settings")}
      >
        <Icon name="settings" />
      </button>
    </footer>
  );
}

function Start() {
  return (
    <section class="tv-start" ref={fitted}>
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
        <Mics />
      </div>
      <Show when={songbook()?.qr}>{(qr) => <Code qr={qr()} name={songbook()?.url ?? ""} class="tv-code" />}</Show>
    </section>
  );
}

/** Tonight's singers, as the phones joined them. A click removes one, after a question. */
function Sofa() {
  return (
    <Show when={party().evening.length > 0}>
      <p class="tv-kicker tv-sofa-title">{t("tv.on_the_sofa")}</p>
      <div class="tv-chips">
        <For each={party().evening}>
          {(name) => (
            <button type="button" class="tv-chip" data-do="remove-singer" aria-label={t("tv.remove_singer", name)} title={tip(t("tv.remove_singer", name))} onClick={() => askRemove(name)}>
              <span>{name}</span>
              <Icon name="close" />
            </button>
          )}
        </For>
      </div>
    </Show>
  );
}

/** The four microphones: who holds which, and which one hears a voice now. */
function Badge(props: { mic: number }) {
  const mark = () => party().players.find((player) => player.id === props.mic)?.mark ?? "plain";
  return <span aria-hidden="true" class={`uks-badge mark-${mark()}`} style={{ "--c": playerColor(props.mic) }} />;
}

function Mics() {
  return (
    <Show when={party().floor.mics.some((mic) => mic.usable)}>
      <p class="tv-kicker tv-sofa-title">{t("tv.mics")}</p>
      <div class="tv-mics">
        <For each={party().floor.mics.filter((mic) => mic.usable)}>
          {(mic) => (
            <span
              class="tv-mic"
              data-usable={mic.usable ? "true" : "false"}
              data-speaking={mic.speaking ? "true" : "false"}
              style={{ "--singer": playerColor(mic.mic) }}
            >
              <strong>
                <Badge mic={mic.mic} /> {mic.label}
              </strong>
              <small>{mic.holder ? whoName(mic.holder) : t("tv.mic_free")}</small>
            </span>
          )}
        </For>
      </div>
      <p class="tv-hint">{t("tv.mics_hint")}</p>
    </Show>
  );
}

function Between() {
  return (
    <section class="tv-between" data-picture={waitsWithPicture() ? picture() : "None"} ref={fitted}>
      {/* The TV's ground, over the next song's picture below the page until its first frame is out */}
      <div class="tv-video" />
      <div class="tv-next">
        <p class="tv-kicker">{t("tv.up_next")}</p>
        <Show when={upNext()} fallback={<Loading />}>
          {(next) => <NextSong next={next()} />}
        </Show>
      </div>
      <Show when={later().length > 0 || songbook()?.qr}>
        <aside class="tv-then">
          <Show when={later().length > 0}>
            <p class="tv-kicker">{t("tv.then")}</p>
            <ol>
              <For each={later().slice(0, 5)}>
                {(entry) => (
                  <li>
                    <span class="tv-then-song">
                      <strong>{entry.song.title}</strong>
                      <small>{entry.song.artist}</small>
                    </span>
                    <span class="tv-then-who">
                      <For each={queuedSingers(entry)} fallback={<span>{t("tv.whoever_holds")}</span>}>
                        {(singer) => <span style={{ color: singer.color }}>{singer.name}</span>}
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
      </Show>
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
      {/* The title and the artist over the song's own video, as in the drawing: no picture of its own (owner) */}
      <h1 class="tv-title">{song().title}</h1>
      <p class="tv-lead">
        {song().artist}
        <Show when={song().isDuet}> · {t("tv.duet")}</Show>
      </p>
      <div class="tv-singers">
        <For each={props.next.lanes}>{(take) => <Lane take={take} duet={song().isDuet} />}</For>
      </div>
      <p class="tv-start-pill" data-starting={startsWhenLoaded() || !!party().stage.loading ? "true" : "false"}>
        {party().stage.loading
          ? t("tv.loading")
          : props.next.lanes.some((take) => take.mic != null)
            ? t("tv.voice_start_hint")
            : t("tv.start_hint")}
      </p>
    </>
  );
}

/** One singer of the next song: which microphone to take, from whom, and whether their voice was heard in it. */
function Lane(props: { take: FloorTake; duet: boolean }) {
  const mic = () => props.take.mic;
  const what = () => {
    const at = mic();
    if (at == null) return t("tv.lane_no_mic");
    if (props.take.from) return t("tv.lane_takes_from", micLabel(at), whoName(props.take.from));
    return props.take.keeps ? t("tv.lane_keeps", micLabel(at)) : t("tv.lane_takes", micLabel(at));
  };
  return (
    <div
      class="tv-singer"
      data-heard={props.take.heard ? "true" : "false"}
      style={{ "--singer": mic() != null ? playerColor(mic()!) : "#ffffff55" }}
    >
      <strong>
        <Show when={mic()}>{(at) => <Badge mic={at()} />}</Show> {whoName(props.take.who)}
        <Show when={props.take.who.name && props.duet && props.take.voice != null}>
          {" "}
          · {props.take.voiceName ? t("tv.sings_part", props.take.voiceName) : t("tv.lane_voice", (props.take.voice ?? 0) + 1)}
        </Show>
      </strong>
      <Show when={props.take.who.name}>
        <small>{props.take.heard ? t("tv.lane_heard") : what()}</small>
        <Show when={mic()}>{(at) => <small class="tv-difficulty">{singerDifficulty(at())}</small>}</Show>
      </Show>
    </div>
  );
}
