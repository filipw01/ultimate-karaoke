import { createSignal } from "solid-js";
import { addFolder } from "../panels/sources";
import { t } from "../texts";
import { Icon } from "../ui/icon";

/** In the place of the list of folders while there is none. */
export function FolderButton() {
  const [choosing, setChoosing] = createSignal(false);
  const choose = async () => {
    setChoosing(true);
    await addFolder();
    setChoosing(false);
  };
  return (
    <span class="no-folder">
      <span class="small bad">{t("add.no_folder")}</span>
      <button type="button" class="button" data-do="add-folder" disabled={choosing()} onClick={() => void choose()}>
        <Icon name="folder" class="md" />
        {t("add.choose_folder")}
      </button>
    </span>
  );
}
