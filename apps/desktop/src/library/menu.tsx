import { For, Show, onSettled } from "solid-js";
import { attempt, mode } from "../app-state";
import { type SongRow, commands } from "../bindings";
import { canRegenerate } from "../creator/add";
import { edit, jobOfSong, openAdd, remove, setFixing } from "../creator/state";
import { t } from "../texts";
import { activePlayers, enqueue, load, playerName } from "../party/state";
import { PlayerMark } from "../party/who";
import { loadPreview } from "../sound/player";
import { listKeys } from "../ui/controls";
import { Icon, type IconName } from "../ui/icon";
import { changeMark, isAvailable, markOf, openDetails, setMenu } from "./state";

/** What can be done with a song: right click, or the three dots of its row. */
export function SongMenu(props: { song: SongRow; x: number; y: number }) {
  let menu!: HTMLDivElement;
  const close = () => setMenu(undefined);
  const mark = () => markOf(props.song.id);

  onSettled(() => {
    // Beside the pointer, but in the window
    menu.style.left = `${Math.min(props.x, innerWidth - menu.offsetWidth - 8)}px`;
    menu.style.top = `${Math.min(props.y, innerHeight - menu.offsetHeight - 8)}px`;
    menu.focus();
    const outside = (event: PointerEvent) => {
      if (!menu.contains(event.target as Node)) close();
    };
    window.addEventListener("pointerdown", outside);
    window.addEventListener("wheel", close, { passive: true });
    return () => {
      window.removeEventListener("pointerdown", outside);
      window.removeEventListener("wheel", close);
    };
  });

  const item = (icon: IconName, label: () => string, key: string, act?: () => void) => (
    <button
      type="button"
      role="menuitem"
      disabled={!act}
      onClick={() => {
        close();
        act?.();
      }}
    >
      <Icon name={icon} />
      {label()}
      <kbd>{key}</kbd>
    </button>
  );
  const song = () => props.song.id;
  const playable = (act: () => void) => (isAvailable(props.song) ? act : undefined);
  const job = () => jobOfSong(song());
  const session = () => job()?.item.id;
  return (
    <div class="menu" role="menu" tabindex="-1" ref={(el) => (menu = el)} onKeyDown={(event) => listKeys(event, close)}>
      <Show
        when={mode() === "creator"}
        fallback={
          <>
            {item("play", () => t("library.preview"), t("keys.enter"), playable(() => void loadPreview(song())))}
            {item("queue", () => t("library.add_queue"), "Q", playable(() => void enqueue(song())))}
            <Show when={activePlayers().length > 1}>
              <div class="for-one" role="group" aria-label={t("party.who_sings")}>
                <For each={activePlayers()}>
                  {(id) => (
                    <button
                      type="button"
                      role="menuitem"
                      data-player={id}
                      disabled={!isAvailable(props.song)}
                      aria-label={`${t("library.add_queue")}: ${playerName(id)}`}
                      onClick={() => {
                        close();
                        void enqueue(song(), [id]);
                      }}
                    >
                      <PlayerMark id={id} />
                    </button>
                  )}
                </For>
              </div>
            </Show>
            {item("playCircle", () => t("library.load_into_game"), "L", playable(() => void load({ Library: song() })))}
          </>
        }
      >
        {item("edit", () => t("creator.edit"), t("keys.enter"), props.song.chart ? () => void edit(props.song) : undefined)}
        <Show when={job()?.state === "attention"}>{item("build", () => t("fix.title"), "", () => setFixing([session()!]))}</Show>
        <Show when={canRegenerate(props.song) && job()?.state !== "queued" && job()?.state !== "running"}>
          {item("refresh", () => t("creator.again"), "", () => openAdd([{ kind: "song", song: props.song }]))}
        </Show>
        <Show when={job() && job()?.state !== "running"}>{item("remove", () => t("creator.remove"), "", () => void remove([session()!]))}</Show>
      </Show>
      <Show when={props.song.sourceId}>
        <hr />
        {item("favourite", () => t(mark().favourite ? "library.remove_favourite" : "library.favourite_menu"), "H", () =>
          void changeMark(song(), { favourite: !mark().favourite }))}
        {item("report", () => t(mark().broken ? "library.not_broken" : "library.mark_broken"), "", () =>
          void changeMark(song(), { broken: !mark().broken }))}
        <hr />
        <Show
          when={props.song.sourceId === "usdb"}
          fallback={item("folder", () => t("app.show_in_folder"), "", () => void attempt(commands.showSongInFolder(song())))}
        >
          {item("youtube", () => t("details.open_usdb"), "", () => void attempt(commands.openSongOnUsdb(song())))}
        </Show>
        {item("info", () => t("library.details"), "I", () => void openDetails(song()))}
      </Show>
    </div>
  );
}
