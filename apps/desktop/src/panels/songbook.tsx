import { FullScreenCode, Songbook, TITLES } from "@uk/dj-panels";
import { Show } from "solid-js";
import { page } from "../app-state";
import { displays } from "../displays/state";
import { closeCode, isCodeFullScreen, songbook, songbookHost } from "../sound/songbook";
import { t } from "../texts";
import { Panel } from "./panel";

export function SongbookPanel() {
  return (
    <Panel title={t(TITLES.songbook)}>
      <Show when={songbook()}>{(view) => <Songbook page={page} view={{ ...view(), isCodeFullScreen: isCodeFullScreen() }} host={songbookHost} />}</Show>
    </Panel>
  );
}

/** Without a display the guests look at this window: the code over all of it. */
export function CodeOnWindow() {
  const isHere = () => isCodeFullScreen() && !displays()?.displays.some((display) => display.isOpen);
  return (
    <Show when={isHere() && songbook()}>
      {(view) => (
        <FullScreenCode page={page} qr={view().qr!} url={view().url ?? ""} pin={view().status.pinEnabled ? view().status.pin : null} close={closeCode} />
      )}
    </Show>
  );
}
