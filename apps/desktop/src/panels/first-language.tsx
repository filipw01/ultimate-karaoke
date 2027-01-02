import { For, Show, createSignal } from "solid-js";
import { chooseLanguage, info } from "../app-state";
import { language, t } from "../texts";
import { Dialog } from "../ui/dialog";

/** Undefined: at the first start, and never over a check. */
const [isAsked, setAsked] = createSignal<boolean | undefined>(undefined);
export const askForLanguage = () => setAsked(true);
export const asksLanguage = () => isAsked() ?? (!!info() && !info()!.language_chosen && !info()!.check);

/** At the first start: which language? The system's is chosen already. One click switches the app at once, OK keeps it. */
export function FirstLanguage() {
  const keep = async () => {
    await chooseLanguage(language());
    setAsked(false);
  };
  return (
    <Show when={asksLanguage()}>
      <Choice keep={() => void keep()} />
    </Show>
  );
}

function Choice(props: { keep: () => void }) {
  return (
    <Dialog class="ukc-dialog first-language" title={t("language.title")} close={() => props.keep()}>
      <div class="body">
        <p class="muted small">{t("language.hint")}</p>
        <div class="languages" role="radiogroup" aria-label={t("language.title")}>
          <For each={info()!.languages}>
            {({ code, name }) => (
              <button type="button" role="radio" lang={code} aria-checked={language() === code ? "true" : "false"} onClick={() => void chooseLanguage(code)}>
                {name}
              </button>
            )}
          </For>
        </div>
      </div>
      <div class="foot">
        <button type="button" class="button go" data-do="keep-language" onClick={() => props.keep()}>{t("language.ok")}</button>
      </div>
    </Dialog>
  );
}
