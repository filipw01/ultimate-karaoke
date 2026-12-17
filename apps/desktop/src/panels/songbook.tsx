import { FullScreenCode, Songbook, TITLES } from "@uk/dj-panels";
import { Show, createEffect } from "solid-js";
import { page } from "../app-state";
import { isSinging } from "../party/state";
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

/** For guests who look at this window: the code over all of it. It is over when a song begins. */
export function CodeOnWindow() {
  createEffect(isSinging, (singing) => void (singing && closeCode()));
  return (
    <Show when={isCodeFullScreen() && songbook()}>
      {(view) => (
        <FullScreenCode page={page} qr={view().qr!} url={view().url ?? ""} pin={view().status.pinEnabled ? view().status.pin : null} close={closeCode} />
      )}
    </Show>
  );
}
