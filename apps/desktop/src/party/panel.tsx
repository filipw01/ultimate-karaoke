import { For, Show, createMemo, createSignal } from "solid-js";
import { attempt, tip } from "../app-state";
import { type Guest, type LyricsHiding, type PartySong, type PlaybackState, type QueueEntry, type Singer, commands } from "../bindings";
import { select } from "../library/state";
import { type TextKey, t } from "../texts";
import { Toggle } from "../ui/controls";
import { Icon, type IconName } from "../ui/icon";
import { placeAt } from "./singers";
import { activePlayers, isSinging, load, loadNext, openWho, party } from "./state";
import { PlayerChoice, PlayerMark } from "./who";

/** Beside the library in DJ mode: the song on stage, the players, what guests ask for, and what comes next. */
export function PartyPanel() {
  return (
    <>
      <OnStage />
      <Players />
      <Requests />
      <Queue />
    </>
  );
}

function IconButton(props: { icon: IconName; label: string; act: () => void; disabled?: boolean; do?: string }) {
  return (
    <button type="button" class="icon-button" data-do={props.do} title={tip(props.label)} aria-label={props.label} disabled={props.disabled} onClick={() => props.act()}>
      <Icon name={props.icon} class="md" />
    </button>
  );
}

// --- The stage ---

const STATES: Record<PlaybackState, TextKey> = {
  Idle: "game_player.status_idle",
  Loaded: "game_player.status_ready",
  Preview: "game_player.status_preview",
  Countdown: "game_player.starting",
  Playing: "game_player.status_playing",
  Paused: "game_player.status_paused",
  Score: "game_player.status_score",
};

/** In the order of the slider. */
const HIDING: { hiding: LyricsHiding; about: TextKey }[] = [
  { hiding: "None", about: "dj.hide_lyrics_0" },
  { hiding: "LastWord", about: "dj.hide_lyrics_1" },
  { hiding: "EveryThirdWord", about: "dj.hide_lyrics_2" },
  { hiding: "EveryOtherWord", about: "dj.hide_lyrics_3" },
  { hiding: "AllButFirstWord", about: "dj.hide_lyrics_4" },
  { hiding: "All", about: "dj.hide_lyrics_5" },
];

function OnStage() {
  const stage = () => party().stage;
  const press = () => void attempt(commands.transport(stage().playButton));
  const playTip = () => {
    if (stage().playButton === "Pause") return t("game_player.pause");
    if (stage().playButton === "Resume") return t("game_player.resume");
    return t(stage().state === "Score" ? "game_player.play_again" : "game_player.play");
  };
  return (
    <section class="card stage" data-state={stage().state}>
      <span class="label">{t("game_player.game_player")}</span>
      <Show
        when={stage().loading}
        fallback={(
          <Show when={stage().song} fallback={<p class="muted small">{t("game_player.status_idle")}</p>}>
            {(song) => (
              <>
                <SongLines song={song()} guest={stage().guest} />
                <div class="setting">
                  <span class="small muted">{t(STATES[stage().state])}</span>
                  <SingersButton singers={stage().singers} disabled={isSinging()} open={() => openWho({ entryId: null })} />
                </div>
              </>
            )}
          </Show>
        )}
      >
        {(title) => (
          <div class="setting">
            <span class="small ellipsis">{t("game_player.loading_song", title())}</span>
            <IconButton icon="close" label={t("player.cancel_loading")} do="cancel-loading" act={() => void attempt(commands.cancelLoading())} />
          </div>
        )}
      </Show>
      <div class="transport">
        <button type="button" class="button go" data-do="play" title={tip(playTip())} aria-label={playTip()} disabled={!stage().canPlay} onClick={press}>
          <Icon name={stage().playButton === "Pause" ? "pause" : "play"} class="md" />
        </button>
        <button
          type="button"
          class="button stop"
          data-do="stop"
          title={tip(t("game_player.stop_show_scores"))}
          aria-label={t("game_player.stop_show_scores")}
          disabled={!stage().canStop}
          onClick={() => void attempt(commands.transport("Stop"))}
        >
          <Icon name="stop" class="md" />
        </button>
        <IconButton
          icon="home"
          label={t("game_player.displays_start_view_song")}
          do="home"
          disabled={!stage().canHome}
          act={() => void attempt(commands.transport("Home"))}
        />
      </div>
      <Round />
      <p class="muted small">{t("party.nothing_heard_yet")}</p>
    </section>
  );
}

/** How hard the round is: lyrics known by heart, and a song that changes its speed. */
function Round() {
  const stage = () => party().stage;
  const step = () => HIDING.findIndex(({ hiding }) => hiding === stage().lyricsHiding);
  const about = () => t(HIDING[step()]!.about);
  return (
    <>
      <label class="setting">
        <span class="small">{t("dj.hide_lyrics")}</span>
        <input
          type="range"
          min={0}
          max={HIDING.length - 1}
          step={1}
          value={step()}
          aria-valuetext={about()}
          data-do="hide-lyrics"
          onInput={(event) => void attempt(commands.setLyricsHiding(HIDING[Number(event.currentTarget.value)]!.hiding))}
        />
      </label>
      <span class="small muted">{about()}</span>
      <div class="setting">
        <span class="small">{t("dj.speed_round")}</span>
        <Toggle label={t("dj.speed_round")} on={stage().speedRound} change={(on) => void attempt(commands.setSpeedRound(on))} />
      </div>
    </>
  );
}

function SongLines(props: { song: PartySong; guest: Guest | null | undefined }) {
  return (
    <div class="song-lines" title={tip(props.song.unavailable ?? undefined)}>
      <div class="first">
        <Show when={props.song.isDuet}><Icon name="group" class="sm duet" tip={tip(t("library.duet_two_voices"))} /></Show>
        <span class="ellipsis">{props.song.title}</span>
      </div>
      <div class="small muted ellipsis">
        {props.song.artist}
        <Show when={props.guest}>
          {(guest) => (
            <span class={["guest", { before: guest().fromBefore }]} title={tip(t(guest().fromBefore ? "queue.requested_before_restart" : "queue.requested_songbook"))}>
              <Icon name="mic" class="sm" />
              {guest().name}
            </span>
          )}
        </Show>
      </div>
    </div>
  );
}

function SingersButton(props: { singers: readonly Singer[]; disabled?: boolean; open: () => void }) {
  const isDuet = () => props.singers.some((singer) => singer.voice !== 0);
  return (
    <button type="button" class="singers" data-do="who" aria-label={t("party.who_sings")} title={tip(t("party.who_sings"))} disabled={props.disabled} onClick={() => props.open()}>
      <For each={props.singers} keyed={(singer) => singer.playerId}>
        {(singer) => <PlayerMark id={singer().playerId} voice={isDuet() ? singer().voice : undefined} />}
      </For>
    </button>
  );
}

// --- The players ---

function Players() {
  const all = () => party().players;
  const next = () => all().find((player) => !player.active)?.id;
  const last = () => activePlayers().at(-1);
  const set = (id: number | undefined, active: boolean) => id !== undefined && void attempt(commands.setPlayerActive(id, active));
  return (
    <section class="players">
      <div class="setting">
        <span class="label">{t("party.players")}</span>
        <span class="stepper">
          <IconButton icon="minus" label={t("party.fewer")} do="fewer" disabled={activePlayers().length < 2} act={() => set(last(), false)} />
          <strong data-count="">{activePlayers().length}</strong>
          <IconButton icon="add" label={t("party.more")} do="more" disabled={next() === undefined} act={() => set(next(), true)} />
        </span>
      </div>
      <Show when={activePlayers().length > 1}>
        <span class="small muted">{t("party.new_songs_for")}</span>
        <PlayerChoice label={t("party.new_songs_for")} chosen={party().newSongsFor} change={(players) => void attempt(commands.setNewSongsFor(players))} />
      </Show>
    </section>
  );
}

// --- What guests ask for ---

function Requests() {
  return (
    <Show when={party().requests.length}>
      <section class="requests">
        <span class="label">{t("queue.requests_title", party().requests.length)}</span>
        <For each={party().requests} keyed={(request) => request.id}>
          {(request) => (
            <div class={["party-entry", { unavailable: request().song.unavailable !== null }]} data-request={request().id}>
              <SongLines song={request().song} guest={request().guest} />
              <span class="acts">
                <IconButton icon="playCircle" label={t("game_player.load_tip")} do="load" disabled={!party().stage.canLoad} act={() => void load({ Request: request().id })} />
                <IconButton icon="check" label={t("queue.add_queue")} do="accept" act={() => void attempt(commands.acceptRequest(request().id))} />
                <IconButton icon="close" label={t("queue.dismiss")} do="dismiss" act={() => void attempt(commands.dismissRequest(request().id))} />
              </span>
            </div>
          )}
        </For>
      </section>
    </Show>
  );
}

// --- The queue ---

function Queue() {
  const queue = () => party().queue;
  const count = createMemo(() => queue().length);
  let list!: HTMLDivElement;
  /** An entry is dragged: where it would land. */
  const [drag, setDrag] = createSignal<{ id: number; from: number; to: number } | undefined>(undefined);

  const grab = (entry: QueueEntry, from: number) => (event: PointerEvent & { currentTarget: HTMLElement }) => {
    if (event.button !== 0) return;
    event.preventDefault();
    const grip = event.currentTarget;
    const rows = [...list.children] as HTMLElement[];
    const landing = (y: number) => placeAt(y, rows.map((row) => row.getBoundingClientRect()).map(({ top, height }) => top + height / 2), from);
    const move = ({ clientY }: PointerEvent) => {
      const { top, bottom } = list.getBoundingClientRect();
      if (clientY < top + 20) list.scrollBy(0, -8);
      if (clientY > bottom - 20) list.scrollBy(0, 8);
      setDrag({ id: entry.id, from, to: landing(clientY) });
    };
    const end = (dropped: boolean) => {
      events.abort();
      const to = drag()?.to;
      setDrag(undefined);
      if (dropped && to !== undefined && to !== from) void attempt(commands.moveInQueue(entry.id, to));
    };
    const events = new AbortController();
    const { signal } = events;
    grip.setPointerCapture(event.pointerId);
    grip.addEventListener("pointermove", move, { signal });
    grip.addEventListener("pointerup", () => end(true), { signal });
    grip.addEventListener("pointercancel", () => end(false), { signal });
  };
  const line = (index: number) => {
    const now = drag();
    if (!now || now.to === now.from || now.to !== index) return undefined;
    return now.to < now.from ? "above" : "below";
  };

  return (
    <section class="queue">
      <div class="setting">
        <span class="label">{t("queue.queue_title", count())}</span>
        <span class="acts">
          <IconButton icon="skipNext" label={t("queue.load_next_tip")} do="load-next" disabled={!count() || !party().stage.canLoad} act={() => void loadNext()} />
          <IconButton icon="clearAll" label={t("queue.clear_queue")} do="clear" disabled={!count()} act={() => void attempt(commands.clearQueue())} />
        </span>
      </div>
      <Show when={count()} fallback={<p class="muted small">{t("queue.queue_empty_add_songs")}</p>}>
        <div class="party-entries" role="list" ref={(el) => (list = el)}>
          <For each={queue()} keyed={(entry) => entry.id}>
            {(entry, index) => (
              <div
                role="listitem"
                data-entry={entry().id}
                class={["party-entry", line(index()), { unavailable: entry().song.unavailable !== null, dragged: drag()?.id === entry().id }]}
                onClick={() => select(entry().song.id)}
              >
                <span class="grip" title={tip(t("game_player.drag_move"))} onPointerDown={(event) => grab(entry(), index())(event)}>
                  {index() + 1}
                </span>
                <SongLines song={entry().song} guest={entry().guest} />
                <SingersButton singers={entry().singers} open={() => openWho({ entryId: entry().id })} />
                <span class="acts">
                  <IconButton icon="playCircle" label={t("game_player.load_tip")} do="load" disabled={!party().stage.canLoad} act={() => void load({ Queue: entry().id })} />
                  <IconButton icon="up" label={t("queue.move_up")} do="up" disabled={index() === 0} act={() => void attempt(commands.moveInQueue(entry().id, index() - 1))} />
                  <IconButton icon="down" label={t("queue.move_down")} do="down" disabled={index() === count() - 1} act={() => void attempt(commands.moveInQueue(entry().id, index() + 1))} />
                  <IconButton icon="close" label={t("queue.remove")} do="remove" act={() => void attempt(commands.removeFromQueue(entry().id))} />
                </span>
              </div>
            )}
          </For>
        </div>
      </Show>
    </section>
  );
}
