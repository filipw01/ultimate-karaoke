import { For } from "solid-js";
import { setShortcutsOpen } from "../app-state";
import { type TextKey, t } from "../texts";
import { Dialog } from "../ui/dialog";

export const ctrl = (key: string) => `${t("keys.ctrl")}+${key}`;
export const shift = (key: string) => `${t("keys.shift")}+${key}`;

const GROUPS: { title: TextKey; keys: [() => string, TextKey][] }[] = [
  {
    title: "shortcuts.group_search",
    keys: [
      [() => `/  ${ctrl("F")}`, "shortcuts.search"],
      [() => `↓  ${t("keys.enter")}`, "shortcuts.search_to_list"],
      [() => "Esc", "shortcuts.search_clear"],
    ],
  },
  {
    title: "shortcuts.group_song",
    keys: [
      [() => "↑  ↓", "shortcuts.song_move"],
      [() => t("keys.enter"), "shortcuts.song_preview"],
      [() => "L", "shortcuts.song_game"],
      [() => "Q", "shortcuts.song_queue"],
      [() => "I", "shortcuts.song_details"],
      [() => "H", "shortcuts.song_favourite"],
    ],
  },
  {
    title: "shortcuts.group_preview",
    keys: [
      [() => t("keys.space"), "shortcuts.preview_play"],
      [() => shift("Q"), "shortcuts.preview_queue"],
      [() => shift("L"), "shortcuts.preview_game"],
      [() => `${shift("↑")}  ↓`, "shortcuts.preview_volume"],
    ],
  },
  {
    title: "shortcuts.group_game",
    keys: [
      [() => ctrl("P"), "shortcuts.game_play"],
      [() => ctrl("E"), "shortcuts.game_stop"],
      [() => ctrl("S"), "shortcuts.game_home"],
      [() => ctrl("G"), "shortcuts.game_ready"],
      [() => ctrl("→"), "game_player.skip_forward"],
      [() => ctrl(shift("→")), "game_player.skip_to_lyrics_tip"],
      [() => `${ctrl("↑")}  ↓`, "shortcuts.game_volume"],
    ],
  },
  {
    title: "shortcuts.group_panels",
    keys: [
      [() => "G", "shortcuts.game_player"],
      [() => "1 – 7", "shortcuts.panels"],
      [() => "Esc", "shortcuts.close"],
      [() => "?", "shortcuts.overview"],
    ],
  },
  {
    title: "shortcuts.group_single",
    keys: [
      [() => t("keys.space"), "shortcuts.single_pause"],
      [() => "Esc", "shortcuts.single_esc"],
      [() => "↑  ↓", "shortcuts.single_volume"],
      [() => "→", "game_player.skip_forward"],
      [() => shift("→"), "game_player.skip_to_lyrics"],
    ],
  },
  {
    title: "shortcuts.group_display",
    keys: [
      [() => "F", "shortcuts.display_fullscreen"],
      [() => "Esc", "shortcuts.display_leave"],
      [() => `${ctrl("P")}  ${ctrl("E")}`, "shortcuts.display_game"],
      [() => ctrl("→"), "game_player.skip_forward"],
      [() => ctrl(shift("→")), "game_player.skip_to_lyrics"],
    ],
  },
];

export function Shortcuts() {
  return (
    <Dialog class="shortcuts" title={t("shortcuts.title")} close={() => setShortcutsOpen(false)}>
      <div class="body">
        <For each={GROUPS}>
          {(group) => (
            <section>
              <span class="label">{t(group.title)}</span>
              <For each={group.keys}>
                {([keys, text]) => (
                  <div class="setting">
                    {t(text)}
                    <kbd>{keys()}</kbd>
                  </div>
                )}
              </For>
            </section>
          )}
        </For>
      </div>
    </Dialog>
  );
}
