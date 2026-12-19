/** The engine in the page: its state, and the client for the port it listens on. */

import { type EngineClient, EngineError, createEngineClient } from "@uk/engine-client";
import { createSignal, flush } from "solid-js";
import { attempt, say, sayProblem } from "../app-state";
import { type EngineStatus, commands, events } from "../bindings";
import { t } from "../texts";
import { Declined, withOffer } from "./fetching";

const [engine, setEngine] = createSignal<EngineStatus | undefined>(undefined);
export { engine };

const waiting = new Set<() => void>();

export async function startEngineState() {
  await events.engineChanged.listen(({ payload }) => show(payload));
  show(await commands.engineStatus());
}

function show(status: EngineStatus) {
  setEngine(status);
  flush();
  for (const look of [...waiting]) look();
}

let made: { port: number; client: EngineClient } | undefined;

/** Only while the engine answers. */
export function client(): EngineClient | undefined {
  const status = engine();
  const port = status?.port;
  if (!port || (status.state !== "Ready" && status.state !== "Busy")) return undefined;
  if (made?.port !== port) made = { port, client: createEngineClient({ baseUrl: `http://127.0.0.1:${port}/api`, log: null }) };
  return made.client;
}

/** Starts the engine if it does not run, and waits until it answers. */
export async function ensureEngine(): Promise<EngineClient | undefined> {
  const now = client();
  if (now) return now;
  return new Promise((done) => {
    const look = () => {
      const ready = client();
      if (!ready && engine()?.state !== "Failed") return;
      waiting.delete(look);
      done(ready);
    };
    void attempt(commands.startEngine()).then(look);
    waiting.add(look);
  });
}

/** In plain words: the engine's own explanation, or that it is gone. */
export function reasonFor(error: unknown): string {
  if (error instanceof EngineError) return error.detail;
  if (error instanceof Declined) return error.message;
  // What `fetch` throws when nobody answers
  return error instanceof TypeError ? t("creator.engine_gone") : String(error);
}

/** Asks the engine, which is started if need be. What went wrong is told, and the answer is undefined. */
export async function ask<T>(question: (engine: EngineClient) => Promise<T>): Promise<T | undefined> {
  const engine = await ensureEngine();
  if (!engine) return void say("Warning", () => t("creator.engine_gone"));
  try {
    return await withOffer(engine, question);
  } catch (error) {
    if (error instanceof Declined) return undefined;
    if (error instanceof EngineError) return void sayProblem(error);
    return void say("Warning", reasonFor(error));
  }
}
