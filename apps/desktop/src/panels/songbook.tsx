import { FullScreenCode } from "@uk/sofa";
import { Show } from "solid-js";
import { page } from "../app-state";
import { closeCode, isCodeFullScreen, songbook } from "../sound/songbook";

/** For guests across the room: the code over all of the window. */
export function CodeOnWindow() {
  return (
    <Show when={isCodeFullScreen() && songbook()}>
      {(view) => (
        <FullScreenCode page={page} qr={view().qr!} url={view().url ?? ""} pin={view().status.pinEnabled ? view().status.pin : null} close={closeCode} />
      )}
    </Show>
  );
}
