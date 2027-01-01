/**
 * The TV when no song runs (docs/ui/tv-start.html, tv-microphones.html): the start of the evening with the code to scan,
 * and between the songs what comes next and after it. Enter starts the next song.
 */
import { For, Show, createEffect } from "solid-js";
import { appName, attempt, tip } from "../app-state";
import { commands } from "../bindings";
import { askRemove } from "../party/sessions";
import { party, playerColor } from "../party/state";
import { songbook } from "../sound/songbook";
import { t } from "../texts";
import { fitted } from "./fit";
import { held } from "../shell/places";
import { Icon } from "../ui/icon";
import { Cover } from "./cover";
import { PauseScreen } from "./pause";
import { picture, waitsWithPicture } from "./picture";
import type { FloorTake_Deserialize as FloorTake } from "../bindings";
import { CODE_DARK, CODE_LIGHT, PAIRS_FROM, rowPlan } from "@uk/game-view";
import { byVoice, type Seat, seats } from "./seats";
import { type Next, isStart, later, micLabel, queuedSingers, singerDifficulty, upNext, waitedFor, whoName } from "./next";

type Squares = readonly (readonly boolean[])[];

/** One canvas pixel per square, scaled without smoothing. A click shows it over the whole window, for who stands far. */
function Code(props: { qr: Squares; name: string; class: string }) {
  let canvas!: HTMLCanvasElement;
  createEffect(
    () => props.qr,
    (qr) => {
      canvas.width = canvas.height = qr.length;
      const ctx = canvas.getContext("2d")!;
      ctx.fillStyle = CODE_LIGHT;
      ctx.fillRect(0, 0, qr.length, qr.length);
      ctx.fillStyle = CODE_DARK;
      qr.forEach((row, y) => row.forEach((isDark, x) => isDark && ctx.fillRect(x, y, 1, 1)));
    },
  );
  return (
    <button
      type="button"
      class="tv-code-open"
      data-do="show-code"
      aria-label={t("room.code")}
      onClick={(event) => {
        // A click does not focus a button everywhere, and the focus comes back here when the large code closes
        event.currentTarget.focus({ preventScroll: true });
        void attempt(commands.showSongbookCode(true));
      }}
    >
      <canvas class={props.class} role="img" aria-label={props.name} ref={(element) => (canvas = element)} />
    </button>
  );
}

/** The address without "http://", as people type it. */
const address = () => songbook()?.url?.replace(/^https?:\/\//, "");

/** The place of Sing: the start, what comes next, or the paused song. */
export function Tv() {
  return (
    <div class="tv">
      <Show when={!held()} fallback={<PauseScreen />}>
        <Show when={isStart()} fallback={<Between />}>
          <Start />
        </Show>
      </Show>
    </div>
  );
}

function Start() {
  return (
    <section class="tv-start" ref={fitted}>
      <div class="tv-start-words">
        <p class="tv-kicker">{appName()}</p>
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
  return (
    <span aria-hidden="true" class={[`uks-badge mark-${mark()}`, { "tv-phone": isPhone(props.mic) }]} style={{ "--c": playerColor(props.mic) }}>
      <Show when={isPhone(props.mic)}>
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round">
          <rect x="7" y="3" width="10" height="18" rx="2.5" />
          <path d="M11 17.5h2" />
        </svg>
      </Show>
    </span>
  );
}

const isPhone = (mic: number) => !!party().floor.mics.find((it) => it.mic === mic)?.phone;

function Mics() {
  const usable = () => party().floor.mics.filter((mic) => mic.usable);
  /** From five on they stand as the lanes will. */
  const isMany = () => usable().length >= PAIRS_FROM;
  const isFull = (at: number) => isMany() && rowPlan(usable().map(() => null)).places[at]?.of === 1;
  return (
    <Show when={usable().length > 0}>
      <p class="tv-kicker tv-sofa-title">{t("tv.mics")}</p>
      <div class={["tv-mics", { "tv-many": isMany() }]}>
        <For each={usable()}>
          {(mic, at) => (
            <span
              class={["tv-mic", { "tv-full": isFull(at()) }]}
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
      <p class="tv-hint">{t(isMany() ? "tv.mics_hint_many" : "tv.mics_hint")}</p>
    </Show>
  );
}

function Between() {
  const many = () => {
    const next = upNext();
    return !!next && !!seats(next.lanes);
  };
  /** The song whose cover it is: the next one, or what is being loaded, of which only the names are known. */
  const shown = () => upNext()?.song ?? party().stage.loading;
  return (
    <section class={["tv-between", { "tv-many": many() }]} data-picture={waitsWithPicture() ? picture() : "None"} ref={fitted}>
      <Cover songId={upNext()?.song.id} title={shown()?.title ?? ""} artist={shown()?.artist ?? ""} />
      <div class="tv-next">
        <p class="tv-kicker">{t("tv.up_next")}</p>
        <Show when={upNext()} fallback={<Loading />}>
          {(next) => <NextSong next={next()} />}
        </Show>
      </div>
      <Show when={later().length > 0}>
        <aside class="tv-then">
          <p class="tv-kicker">{t("tv.then")}</p>
          <ol>
            <For each={later().slice(0, LATER)}>
              {(entry) => (
                <li>
                  <span class="tv-then-song">
                    <strong>{entry.song.title}</strong>
                    <small>{entry.song.artist}</small>
                  </span>
                  <span class="tv-then-who">
                    <For each={shownSingers(entry)} fallback={<span>{t("tv.whoever_holds")}</span>}>
                      {(singer) => <span style={{ color: singer.color }}>{singer.name}</span>}
                    </For>
                  </span>
                </li>
              )}
            </For>
          </ol>
          <Show when={later().length > LATER}>
            <span class="tv-more">{t("tv.more", later().length - LATER)}</span>
          </Show>
        </aside>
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
    </section>
  );
}

/** Of what comes later, so many are named; the rest are counted. All of them are under Songs. */
const LATER = 2;

/** Many would fill the line: the first, and how many more. */
function shownSingers(entry: Parameters<typeof queuedSingers>[0]) {
  const all = queuedSingers(entry);
  return all.length < PAIRS_FROM ? all : [all[0]!, { name: t("tv.and_others", all.length - 1), color: "inherit" }];
}

function Loading() {
  return (
    <Show when={party().stage.loading}>
      {(loading) => (
        <>
          <h1 class="tv-title">{loading().title}</h1>
          <p class="tv-lead">{loading().artist}</p>
          <p class="tv-status">{t("tv.loading")}</p>
        </>
      )}
    </Show>
  );
}

function NextSong(props: { next: Next }) {
  const song = () => props.next.song;
  const waits = () => waitedFor(props.next.lanes);
  const hasMics = () => props.next.lanes.some((take) => take.mic != null);
  const isLoading = () => !!party().stage.loading;
  return (
    <>
      <h1 class="tv-title">{song().title}</h1>
      <p class="tv-lead">
        {song().artist}
        <Show when={song().isDuet}> · {t("tv.duet")}</Show>
      </p>
      <Show
        when={seats(props.next.lanes)}
        fallback={
          <div class="tv-singers">
            <For each={byVoice(props.next.lanes)}>{(take) => <Lane take={take} duet={song().isDuet} />}</For>
          </div>
        }
      >
        {(all) => (
          <>
            <Rows seats={all().above} voice={all().isDuet ? 0 : undefined} />
            <Rows seats={all().below} voice={all().isDuet ? 1 : undefined} />
            <Rows seats={all().without.map((take) => ({ take, of: 2 }))} voice={undefined} />
          </>
        )}
      </Show>
      {/* What it waits for is a sentence, not a button. Without a microphone nothing is waited for: Enter starts it */}
      <Show when={isLoading() || hasMics()}>
        <p class="tv-status">{isLoading() ? t("tv.loading") : waits() ? t("tv.waiting_for", waits()!) : t("mics.start.all_heard")}</p>
      </Show>
      <Show when={!isLoading()}>
        <p class="tv-hint">{t(hasMics() ? "tv.starts_by_itself" : "tv.start_hint")}</p>
      </Show>
    </>
  );
}

/** What one of many does before the song. */
const doing = (take: FloorTake) => {
  if (take.heard) return t("tv.lane_heard");
  if (take.mic == null) return t("tv.lane_no_mic");
  if (isPhone(take.mic)) return t("tv.lane_phone");
  if (take.from) return t("tv.lane_takes_from", micLabel(take.mic), whoName(take.from));
  return t(take.keeps ? "tv.lane_keeps" : "tv.lane_takes", micLabel(take.mic));
};

const partOf = (take: FloorTake) => take.voiceName?.trim() || t("book.voice", (take.voice ?? 0) + 1);

/** Rows as the lanes will be. `voice`: of a duet, whose words are at this end. */
function Rows(props: { seats: readonly Seat[]; voice: 0 | 1 | undefined }) {
  return (
    <Show when={props.seats.length > 0}>
      <Show when={props.voice !== undefined}>
        <p class="tv-voice">{t(props.voice === 0 ? "tv.upper_words" : "tv.lower_words", partOf(props.seats[0]!.take))}</p>
      </Show>
      <div class="tv-seats">
        <For each={props.seats}>
          {(seat) => (
            <div
              class={["tv-seat", { "tv-full": seat.of === 1, "tv-third": seat.of === 3 }]}
              data-heard={seat.take.heard ? "true" : "false"}
              style={{ "--singer": seat.take.mic != null ? playerColor(seat.take.mic) : "#ffffff55" }}
            >
              <Show when={seat.take.mic}>{(at) => <Badge mic={at()} />}</Show>
              <span>
                <strong>{whoName(seat.take.who)}</strong>
                <small>{doing(seat.take)}</small>
              </span>
            </div>
          )}
        </For>
      </div>
    </Show>
  );
}

/** One singer of the next song: which microphone to take, from whom, and whether their voice was heard in it. */
function Lane(props: { take: FloorTake; duet: boolean }) {
  const mic = () => props.take.mic;
  const what = () => {
    const at = mic();
    if (at == null) return t("tv.lane_no_mic");
    if (isPhone(at)) return t("tv.lane_phone");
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
        <Show when={mic()}>{(at) => <Badge mic={at()} />}</Show>
        <span>
          {whoName(props.take.who)}
          <Show when={props.take.who.name && props.duet && props.take.voice != null}>
            {" "}
            · {props.take.voiceName ? t("tv.sings_part", props.take.voiceName) : t("tv.lane_voice", (props.take.voice ?? 0) + 1)}
          </Show>
        </span>
      </strong>
      <Show when={props.take.who.name}>
        <small>{props.take.heard ? t("tv.lane_heard") : what()}</small>
        <Show when={mic()}>{(at) => <small class="tv-difficulty">{singerDifficulty(at())}</small>}</Show>
      </Show>
    </div>
  );
}
