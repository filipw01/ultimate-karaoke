import { For } from "solid-js";
import { setShortcutsOpen } from "../app-state";
import { type TextKey, t } from "../texts";
import { Dialog } from "../ui/dialog";

const GROUPS: { title: TextKey; keys: [() => string, TextKey][] }[] = [
  {
    title: "shortcuts.group_search",
    keys: [
      [() => `/  ${t("keys.ctrl")}+F`, "shortcuts.search"],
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
    title: "shortcuts.group_panels",
    keys: [
      [() => "G", "shortcuts.game_player"],
      [() => "1 – 7", "shortcuts.panels"],
      [() => "Esc", "shortcuts.close"],
      [() => "?", "shortcuts.overview"],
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
