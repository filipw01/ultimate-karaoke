import { render } from "@solidjs/web";
import { Match, Switch, createSignal } from "solid-js";
import { commands, type RunConfig } from "./bindings";
import { TablePage } from "./table";
import { CanvasPage } from "./canvas";
import { KeysPage } from "./keys";
import { BridgePage } from "./bridge";

window.addEventListener("error", (e) => void commands.logLine(`ERROR ${e.message} ${e.filename}:${e.lineno}`));
window.addEventListener("unhandledrejection", (e) => void commands.logLine(`REJECTED ${String(e.reason)}`));

// Solid's development warnings come through the console; show them in the terminal.
for (const level of ["warn", "error"] as const) {
  const original = console[level];
  console[level] = (...args: unknown[]) => {
    original(...args);
    void commands.logLine(`${level}: ${args.map(String).join(" ").slice(0, 600)}`);
  };
}

const config = await commands.runConfig();

function Menu(props: { onPick: (scenario: string) => void }) {
  return (
    <div class="page">
      <h1>S5: web view</h1>
      <div class="bar">
        <button onClick={() => props.onPick("table")}>Song table</button>
        <button onClick={() => props.onPick("canvas")}>Game canvas</button>
        <button onClick={() => props.onPick("keys")}>Keys and text entry</button>
        <button onClick={() => void commands.finish()}>Close</button>
      </div>
    </div>
  );
}

function App(props: { config: RunConfig }) {
  const [scenario, setScenario] = createSignal(() => props.config.scenario);
  return (
    <Switch fallback={<Menu onPick={setScenario} />}>
      <Match when={scenario() === "table"}><TablePage config={props.config} /></Match>
      <Match when={scenario() === "canvas"}><CanvasPage config={props.config} /></Match>
      <Match when={scenario() === "keys"}><KeysPage config={props.config} /></Match>
      <Match when={scenario() === "bridge"}><BridgePage config={props.config} /></Match>
    </Switch>
  );
}

render(() => <App config={config} />, document.getElementById("root")!);
