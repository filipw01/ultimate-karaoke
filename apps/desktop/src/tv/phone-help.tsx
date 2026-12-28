/**
 * Somebody stands before the browser's warning, where the phone's own page is gone: the TV shows the way through, in the
 * words of that page (docs: micphone-round-1). Only where no song runs. Of several, the one who came last.
 */
import { For, Show } from "solid-js";
import type { PhoneHelp_Deserialize as PhoneHelp } from "../bindings";
import { party } from "../party/state";
import { t } from "../texts";

export function PhoneSign() {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round">
      <rect x="7" y="3" width="10" height="18" rx="2.5" />
      <path d="M11 17.5h2" />
    </svg>
  );
}

const isIphone = (help: PhoneHelp) => help.browser === "iphone";

function asks(help: PhoneHelp) {
  if (help.name) return t(isIphone(help) ? "tv.warning_iphone" : "tv.warning_android", help.name);
  return t(isIphone(help) ? "tv.warning_some_iphone" : "tv.warning_some_android");
}

/** The taps in that browser, in order. */
const steps = (help: PhoneHelp) =>
  isIphone(help) ? [t("phone.iphone_1"), t("phone.iphone_2"), t("phone.iphone_3")] : [t("phone.android_1"), t("phone.android_2", help.address)];

export function PhoneWarning() {
  return (
    <Show when={party().phoneHelp.at(-1)}>
      {(help) => (
        <aside class="tv-warning" role="status">
          <span aria-hidden="true" class="uks-badge tv-phone">
            <PhoneSign />
          </span>
          <div>
            <p>
              <strong>{asks(help())}</strong> {t("tv.warning_address", help().address)}
            </p>
            <ol>
              <For each={steps(help())}>{(step) => <li>{step}</li>}</For>
            </ol>
          </div>
        </aside>
      )}
    </Show>
  );
}
