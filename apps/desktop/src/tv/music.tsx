/** The music between the songs on the TV (docs/ui, rule 16): its switch, what is heard, and another one. */
import { Show } from "solid-js";
import { attempt } from "../app-state";
import { commands } from "../bindings";
import { music } from "../party/state";
import { held } from "../shell/places";
import { t } from "../texts";
import { Toggle } from "../ui/controls";

function switchMusic() {
  const now = music();
  if (now) void attempt(commands.switchMusic(!now.isEnabled));
}

function otherMusic() {
  if (music()?.song) void attempt(commands.skipMusic());
}

export function MusicLine() {
  return (
    <Show when={music()}>
      {(now) => (
        <div class="foot-music">
          <span class="foot-text">♪ {t("volume.between")}</span>
          <Toggle on={now().isEnabled} label={t("volume.between")} change={switchMusic} />
          <Show when={!held() && now().isEnabled && now().song}>
            {(song) => (
              <>
                <span class="foot-song">
                  {song().artist} – {song().title}
                </span>
                <button type="button" class="pill" data-do="other-music" onClick={otherMusic}>
                  {t("tv.music_other")}
                </button>
              </>
            )}
          </Show>
        </div>
      )}
    </Show>
  );
}
