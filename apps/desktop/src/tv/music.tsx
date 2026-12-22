/** The music between the songs on the TV (docs/ui, rule 16): its switch, what is heard, and another one. Keys: M and N. */
import { Show } from "solid-js";
import { attempt } from "../app-state";
import { commands } from "../bindings";
import { music } from "../party/state";
import { t } from "../texts";
import { Toggle } from "../ui/controls";

export function switchMusic() {
  const now = music();
  if (now) void attempt(commands.switchMusic(!now.isEnabled));
}

export function otherMusic() {
  if (music()?.song) void attempt(commands.skipMusic());
}

export function MusicLine() {
  return (
    <Show when={music()}>
      {(now) => (
        <div class="tv-music">
          <span class="tv-music-name">♪ {t("volume.between")}</span>
          <Toggle on={now().isEnabled} label={t("volume.between")} change={switchMusic} />
          <kbd>M</kbd>
          <Show when={now().isEnabled && now().song}>
            {(song) => (
              <>
                <span class="tv-music-song">
                  {song().artist} – {song().title}
                </span>
                <button type="button" class="tv-small" data-do="other-music" onClick={otherMusic}>
                  {t("tv.music_other")} <kbd>N</kbd>
                </button>
              </>
            )}
          </Show>
        </div>
      )}
    </Show>
  );
}
