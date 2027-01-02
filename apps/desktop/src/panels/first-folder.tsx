import { Show, createSignal } from "solid-js";
import { info } from "../app-state";
import { scanning, sources, sourcesKnown } from "../library/state";
import { isSinging } from "../party/state";
import { t } from "../texts";
import { Dialog } from "../ui/dialog";
import { Icon } from "../ui/icon";
import { asksLanguage } from "./first-language";
import { addFolder } from "./sources";

/** "Later" holds until the app's next start, or until something needs the folder. */
const [isLater, setLater] = createSignal(false);
export const askForFolder = () => void setLater(false);

const hasFolder = () => sources().some((source) => source.path !== null);

export const asksFolder = () => sourcesKnown() && !hasFolder() && !isLater() && !!info() && !info()!.check && !asksLanguage() && !isSinging();

/** As long as there is no folder for songs: where should they be kept? After the language, never over a song or a check. */
export function FirstFolder() {
  return (
    <Show when={asksFolder()}>
      <Choice />
    </Show>
  );
}

/** It closes by itself: the folder is in the library before its songs are read. */
function Choice() {
  const [choosing, setChoosing] = createSignal(false);
  const choose = async () => {
    setChoosing(true);
    await addFolder();
    setChoosing(false);
  };
  return (
    <Dialog class="ukc-dialog first-folder" title={t("folder.title")} keep close={() => setLater(true)}>
      <div class="body">
        <p>{t("folder.about")}</p>
        <p class="muted small">{t("folder.hint")}</p>
      </div>
      <div class="foot">
        <button type="button" class="button" data-do="folder-later" onClick={() => setLater(true)}>{t("setup.later")}</button>
        <button type="button" class="button go" data-do="choose-folder" disabled={choosing() || !!scanning()} onClick={() => void choose()}>
          <Icon name="folder" class="md" />
          {t("add.choose_folder")}
        </button>
      </div>
    </Dialog>
  );
}
