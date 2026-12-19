/** The levels for every meter of the page: one channel from the core, open only while somebody draws one. */
import { Channel } from "@tauri-apps/api/core";
import { attempt } from "../app-state";
import type { Meter_Serialize as Meter } from "../bindings";
import { type Levels_Serialize, commands } from "../bindings";

type Levels = Omit<Levels_Serialize, "mics"> & { mics: Meter[] };

type Listener = (levels: Levels) => void;
const listeners = new Set<Listener>();

/** 20 a second while something is heard. Returns the function that ends it. */
export function onLevels(listener: Listener): () => void {
  listeners.add(listener);
  if (listeners.size === 1) {
    const channel = new Channel<Levels_Serialize>();
    channel.onmessage = (levels) => listeners.forEach((listener) => listener(levels));
    void attempt(commands.listenToLevels(channel));
  }
  return () => {
    if (listeners.delete(listener) && !listeners.size) void attempt(commands.stopLevels());
  };
}
