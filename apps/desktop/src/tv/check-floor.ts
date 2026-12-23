/** CHECK_PART=floor (four singers), duo or trio tools/song-check.sh. The phone waits for the TV before speaking into Blue. */
import { chooseLanguage, view } from "../app-state";
import { commands } from "../bindings";
import { changeBadge } from "./check-room";
import { all, expect, one, overTheSong, picture, press, sleep, until, toPlace } from "../check-tools";
import { shownGame } from "../game/game";
import { rows, scanning } from "../library/state";
import { language } from "../texts";
import { party } from "../party/state";

async function bothLanguages(name: string) {
  const previous = language();
  for (const code of ["pl", "en"]) {
    const changed = language() !== code;
    const lastFrame = shownGame?.frames.at(-1);
    await chooseLanguage(code);
    await picture(name + "-" + code);
    if (name === "scores" && changed) expect("scores redrawn in " + code, shownGame?.frames.at(-1) !== lastFrame);
    if (name === "plan") {
      const prompt = document.querySelector(".tv-start-pill");
      expect("start prompt fits in " + code, !!prompt && prompt.getBoundingClientRect().bottom <= innerHeight);
    }
  }
  if (previous !== language()) await chooseLanguage(previous);
}

export async function floorSteps(report: Record<string, unknown>, count: 2 | 3 | 4) {
  await until("the generated song is indexed", () => rows().length === 1 && !scanning());
  await chooseLanguage("en");
  await until("four usable microphones", () => all('.tv-mic[data-usable="true"]').length === 4);
  await toPlace("settings");
  await until("microphone settings", () => all(".uks-swatches").length >= 2);
  await changeBadge("Sky", "violet");
  press("Escape");
  await until(
    "renamed and striped on TV",
    () => all(".tv-mic .mark-striped").length === 1 && all(".tv-mic")[0]!.textContent.includes("Sky"),
  );
  await picture("mics");
  await commands.setSongbookPort(18975);
  await commands.switchSongbook("Pin", false);
  await commands.switchSongbook("Running", true);
  await commands.checkReport("join", "{}");
  await until("assignments before the song", () => party().stage.state === "Loaded" && all(".tv-singer").length === count);
  const plan = all(".tv-singer").map((row) => row.textContent);
  report.plan = plan;
  const pairs = (
    [
      ["Anna", "Sky"],
      ["Bob", "Red"],
      ["Ola", "Green"],
      ["Jan", "Gold"],
    ] as const
  ).slice(0, count);
  for (const [name, mic] of pairs)
    expect(
      `${name} takes ${mic}`,
      plan.some((row) => row.includes(name) && row.includes(mic)),
    );
  expect(
    "Bob chose Hard",
    plan.some((row) => row.includes("Bob") && row.includes("Hard")),
  );
  expect("the others use the house default", plan.filter((row) => row.includes("Medium")).length === count - 1);
  expect("striped in the plan", all(".tv-singer .mark-striped").length === 1);
  expect(
    "duet names",
    ["Freddie Mercury", "David Bowie"].every((part) => plan.some((row) => row.includes(part))),
  );
  await picture("plan");
  await bothLanguages("plan");
  await commands.checkReport("speak", "{}");
  await until("Anna is heard in Blue", () =>
    all('.tv-singer[data-heard="true"]').some((row) => row.textContent.includes("Anna")),
  );
  await picture("heard");
  await bothLanguages("heard");
  if (count === 2) await until("phone switched TV to Polish", () => language() === "pl");
  press("Enter");
  await until("countdown", () => party().stage.state === "Countdown");
  await sleep(600);
  await picture("countdown");
  await bothLanguages("countdown");
  await until("lanes playing", () => party().stage.state === "Playing" && shownGame?.screen.song?.lanes.length === count, 20_000);
  await commands.enqueue(rows()[0]!.id, null);
  await sleep(9000); // Let the virtual ALSA device warning clear before the picture.
  const scores = shownGame?.screen.song?.lanes.map((lane) => lane.score) ?? [];
  report.scores = scores;
  expect("only Blue scored from the generated voice", (scores[0] ?? 0) > 0 && scores.slice(1).every((score) => score === 0));
  const lanes = shownGame?.screen.song?.lanes.map(({ info }) => [info.name, info.micName]) ?? [];
  report.lanes = lanes;
  for (const [name, mic] of pairs)
    expect(
      `${name} sings with ${mic}`,
      lanes.some(([n, m]) => n === name && m === mic),
    );
  expect("no controls over the song", overTheSong().length === 0);
  const info = shownGame?.screen.song?.lanes.find((lane) => lane.info.micName === "Sky")?.info;
  expect("colour and mark reach the lanes", info?.color === "violet" && info.mark === "striped");
  await picture("lanes");
  await bothLanguages("lanes");
  await commands.checkReport("step-lanes", "{}");
  await until("duet scores", () => party().stage.state === "Score", 35000);
  await until("named parts in scores", () =>
    ["Freddie Mercury", "David Bowie"].every((part) => shownGame?.screen.score?.rows.some((row) => row.voiceName === part)),
  );
  const result = () => shownGame?.screen.score;
  await until("next and standings", () => !!result()?.next && result()?.tonight?.[0]?.name === "Anna");
  await sleep(4500);
  expect("actual next singers", result()?.next?.singers?.join() === pairs.map(([name]) => name).join());
  expect("scored rows", result()?.rows.length === count && result()?.rows[0]?.notesHitPercent != null);
  report.result = result();
  await picture("scores");
  await bothLanguages("scores");
  // docs/ui, rule 14: a changed queue leaves the result, "Sing it now" on a phone closes it (tools/floor-phone.py)
  const isResultUp = () => !!document.querySelector(".game-layer canvas");
  await commands.enqueue(rows()[0]!.id, null);
  await sleep(1500);
  expect("a changed queue leaves the result", isResultUp() && party().stage.state === "Score");
  await commands.checkReport("sing-now", "{}");
  await until("a song loaded by a phone closes the result", () => !isResultUp() && party().stage.state === "Loaded");
  await commands.clearQueue();
}

/** A phone takes a microphone whatever place the TV shows, and what it starts from there is sung and scored. */
async function phoneTakesEverywhere(report: Record<string, unknown>) {
  const holder = (mic: number) => party().floor.mics.find((one) => one.mic === mic)?.holder;
  const isHeldBy = (mic: number, name: string) => {
    const who = holder(mic);
    return !!who && "name" in who && who.name === name;
  };
  const allUsable = () => party().floor.mics.length === 4 && party().floor.mics.every((mic) => mic.usable);
  for (const [place, mic, name] of [["sessions", 2, "Ola"], ["workshop", 3, "Bob"]] as const) {
    await toPlace(place);
    // The microphones close, if they do, a moment after the page has come
    await sleep(1500);
    expect(`all four are usable in ${place}`, allUsable());
    await commands.checkReport(`take-${place}`, "{}");
    await until(`${name} takes microphone ${mic} in ${place}`, () => isHeldBy(mic, name));
  }
  await commands.endTheEvening();
  await until("the ended evening's page", () => view() === "sessions" && !!one(".ukp-ended") && !holder(3));
  await sleep(1500);
  expect("all four are usable after the evening", allUsable());
  await commands.checkReport("take-ended", "{}");
  await until("Zosia takes microphone 1 after the evening", () => isHeldBy(1, "Zosia"));

  await toPlace("workshop");
  await sleep(1500);
  await commands.checkReport("sing-from-workshop", "{}");
  await until("a phone starts a song from the Workshop", () => view() === "sing" && party().stage.state === "Playing" && !!shownGame?.screen.song, 30_000);
  await commands.checkReport("sung", "{}");
  const score = () => shownGame?.screen.song?.lanes.find((lane) => lane.info.name === "Zosia")?.score ?? 0;
  await until("it is scored", () => score() > 0, 15_000);
  report.fromWorkshop = score();
  await picture("from-workshop");
}

export async function restartFloor(report: Record<string, unknown>) {
  await until("four microphones again", () => all(".tv-mic").length === 4);
  expect("still marked", all(".tv-mic .mark-striped").length === 1 && party().players[0]?.color === "violet");
  await toPlace("songs");
  await until("singers remembered", () => !!one('.ukp-tonight [data-do="new-songs"] b'));
  expect("the chosen singers are named", !!one('.ukp-tonight [data-do="new-songs"] b')?.textContent.startsWith("Anna, Bob, Ola, Jan"));
  await picture("chosen");
  press("/");
  press("ArrowDown");
  await until("a song has the focus", () => !!document.activeElement?.matches(".ukp-song"));
  press("q");
  await until("song added", () => !!party().queue.length || !!party().stage.song);
  await toPlace("sing");
  await until("same plan", () => all(".tv-singer").length === 4);
  for (const [i, name] of ["Anna", "Bob", "Ola", "Jan"].entries()) {
    expect(
      name + " holds the same microphone",
      party().floor.lanes.some((l) => l.mic === i + 1 && l.who.name === name && l.keeps),
    );
  }
  await picture("remembered");
  await commands.clearQueue();
  await commands.switchSongbook("Running", true);
  await phoneTakesEverywhere(report);
}
