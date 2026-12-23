/** Where one is, how one gets to another place, and what a page asks of the shell around it. */
import type { JSX } from "@solidjs/web";
import { createSignal, onCleanup } from "solid-js";
import { type Targets, type View, setView, view } from "../app-state";
import { leaveWorkshop } from "../creator/editor";
import { gameLayer } from "../game/state";
import { audio } from "../sound/audio";
import { card } from "../sound/player";
import { leavesTheSong } from "../tv/pause";

/** A song waits: the shell lies over it, with the pause screen in the place of Sing. */
export const held = () => !!gameLayer()?.isUp && (card()?.state === "Paused" || leavesTheSong());

/** From the countdown to the end of the result, and while the sync test flashes: nothing of the shell is there. */
export const songRuns = () => (!!gameLayer()?.isUp && !held()) || (!gameLayer()?.isUp && !!audio()?.output.syncTestRuns);

/**
 * To a place, also from inside a page, and to something in it: `go("sessions", { evening: 12 })`. Without a target the place
 * is as one left it. From the Workshop the editor saves first where it has to.
 */
export function go<P extends View>(to: P, target?: Targets[P]) {
  if (view() === "workshop" && to !== "workshop") void leaveWorkshop(to, target);
  else setView(to, target);
}

const steps: (() => boolean)[] = [];

/**
 * In a page's component: what Esc does there, one step back inside the page. False: nothing to go back from, and Esc leads
 * to Sing. The last one that was made is asked first.
 */
export function onBack(step: () => boolean) {
  steps.push(step);
  onCleanup(() => void steps.splice(steps.indexOf(step), 1));
}

export function goBack() {
  if (steps.toReversed().some((step) => step())) return;
  if (view() !== "sing") go("sing");
}

const [footEnd, setFootEnd] = createSignal<(() => JSX.Element) | undefined>(undefined);
export { footEnd };

/** In a page's component: what stands at the right end of the foot while the page is there. */
export function atFootEnd(draw: () => JSX.Element) {
  setFootEnd(() => draw);
  onCleanup(() => setFootEnd((now) => (now === draw ? undefined : now)));
}
