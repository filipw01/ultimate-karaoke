/**
 * `--check <folder>`: drives the interface as a person would, measures, takes pictures and closes the app. Every step
 * that does not come out as expected is written down; the app then ends with code 1. `--check-part creator`: the Creator
 * with invented work (check-creator.ts); `--check-part evening`: the host's side (check-evening.ts). `tv+pl`: each
 * picture also in Polish.
 */

import { commands } from "./bindings";
import { pictureAlsoIn, problems, toPlace } from "./check-tools";

export async function runCheck(asked: string) {
  const [part = "", also] = asked.split("+");
  pictureAlsoIn(also);
  const report: Record<string, unknown> = {};
  window.addEventListener("error", (event) => problems.push(`error in the page: ${event.message}`));
  window.addEventListener("unhandledrejection", (event) => problems.push(`error in the page: ${event.reason}`));
  try {
    if (part === "smoke") {
      // A fresh install has no library, microphones or accounts.
      for (const place of ["songs", "settings", "sing"] as const) await toPlace(place);
      report.title = document.title;
      report.video = await commands.videoStats();
      report.version = (await commands.appInfo()).version;
    } else if (part === "evening") await (await import("./check-evening")).eveningSteps(report);
    else if (part === "sofa") await (await import("./check-phones")).sofaSteps();
    else if (part === "frames") await (await import("./shell/check-frames")).framesSteps(report);
    else if (part === "songs") await (await import("./library/check-songs")).songsSteps(report);
    else if (part === "tv") await (await import("./tv/check-tv")).tvSteps(report);
    else if (part === "room") await (await import("./tv/check-room")).roomSteps();
    else if (part === "between") await (await import("./tv/check-between")).betweenSteps(report);
    else if (part === "names") await (await import("./tv/check-between")).namesSteps();
    else if (part === "oldnames") await (await import("./tv/check-between")).oldNamesSteps();
    else if (part === "start") await (await import("./tv/check-between")).startSteps();
    else if (part.startsWith("awake-")) await (await import("./tv/check-between")).awakeSteps(report, Number(part.slice(6)));
    else if (part === "restart-floor") await (await import("./tv/check-floor")).restartFloor(report);
    else if (part === "floor" || part === "duo" || part === "trio") await (await import("./tv/check-floor")).floorSteps(report, part === "duo" ? 2 : part === "trio" ? 3 : 4);
    else if (part === "eight") await (await import("./tv/check-eight")).eightSteps(report);
    else if (part === "song") await (await import("./game/check-song")).songSteps(report);
    else if (part === "video-preview") await (await import("./game/check-video-preview")).videoPreviewSteps(report, "https://youtu.be/abcdefghijk");
    else if (part.startsWith("soak-")) await (await import("./game/check-soak")).soakSteps(report, Number(part.slice(5)));
    else await (await import("./check-creator")).creatorSteps(report, part);
  } catch (error) {
    problems.push(`stopped: ${error}`);
  }
  report.problems = problems;
  await commands.checkReport("check", JSON.stringify(report, null, 2));
  await commands.checkFinish(problems.length > 0);
}

