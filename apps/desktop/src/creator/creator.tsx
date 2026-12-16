import { Match, Show, Switch, createSignal, onSettled } from "solid-js";
import { attempt } from "../app-state";
import { type EngineStatus, commands, events } from "../bindings";
import { t } from "../texts";
import { Icon } from "../ui/icon";

const [engine, setEngine] = createSignal<EngineStatus | undefined>(undefined);
export { engine };

export async function startEngineState() {
  await events.engineChanged.listen(({ payload }) => setEngine(payload));
  setEngine(await commands.engineStatus());
}

/** The Creator so far: the engine it will work with. */
export function Creator() {
  const state = () => engine()?.state ?? "Stopped";
  onSettled(() => void attempt(commands.engineStatus().then(setEngine)));
  return (
    <div class="creator">
      <p class="muted">{t("mode.creator_later")}</p>
      <section class="card">
        <div class="setting">
          <span class="title">{t("engine.title")}</span>
          <Switch>
            <Match when={state() === "Stopped" || state() === "Failed"}>
              <button type="button" class="button go" onClick={() => void attempt(commands.startEngine())}>
                <Icon name="play" class="md" />
                {t("songbook.start")}
              </button>
            </Match>
            <Match when={true}>
              <button
                type="button"
                class="button stop"
                disabled={state() === "Starting" || state() === "Stopping"}
                onClick={() => void attempt(commands.stopEngine())}
              >
                <Icon name="stop" class="md" />
                {t("songbook.stop")}
              </button>
            </Match>
          </Switch>
        </div>
        <p class="muted">{t("engine.about")}</p>
        <div class="state">
          <span class={["dot", state()]} />
          {t(`engine.state_${state()}`)}
          <Show when={engine()?.version}>
            {(version) => (
              <span class="muted small">
                {version()} · :{engine()?.port} · {engine()?.pid}
              </span>
            )}
          </Show>
        </div>
        <Show when={engine()?.memoryMb}>{(mb) => <span class="muted small">{t("engine.memory", mb())}</span>}</Show>
        <Show when={engine()?.attached}>
          <span class="muted small">{t(engine()?.byHand ? "engine.by_hand" : "engine.attached")}</span>
        </Show>
        <Show when={engine()?.error}>{(error) => <pre>{error()}</pre>}</Show>
        <div>
          <button type="button" class="button plain" onClick={() => void attempt(commands.openEngineLog())}>
            {t("engine.log")}
          </button>
        </div>
      </section>
    </div>
  );
}
