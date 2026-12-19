import { attempt } from "../app-state";
import { commands } from "../bindings";
import { t } from "../texts";

export const addFolder = () => attempt(commands.addSource(t("sources.add_folder_title")));
