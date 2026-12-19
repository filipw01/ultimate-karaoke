/** CHECK_PART=floor tools/song-check.sh. The phone waits for the TV before speaking into Blue. */
import { chooseLanguage } from "../app-state";
import { commands } from "../bindings";
import { all, expect, overTheSong, picture, press, sleep, until } from "../check-tools";
import { shownGame } from "../game/game";
import { rows, scanning } from "../library/state";
import { party } from "../party/state";

export async function floorSteps(report: Record<string, unknown>) {
  await until("the generated song is indexed", () => rows().length === 1 && !scanning());
  await chooseLanguage("en");
  await until("four usable microphones", () => all('.tv-mic[data-usable="true"]').length === 4);
  await picture("mics");
  await commands.setSongbookPort(18975);
  await commands.switchSongbook("Pin", false);
  await commands.switchSongbook("Running", true);
  await commands.checkReport("join", "{}");
  await until("four assignments before the song", () => party().stage.state === "Loaded" && all(".tv-singer").length === 4);
  const plan = all(".tv-singer").map(row => row.textContent);
  report.plan = plan;
  const pairs = [["Anna", "Blue"], ["Bob", "Red"], ["Ola", "Green"], ["Jan", "Gold"]] as const;
  for (const [name, mic] of pairs) expect(`${name} takes ${mic}`, plan.some(row => row.includes(name) && row.includes(mic)));
  expect("Bob chose Hard", plan.some(row => row.includes("Bob") && row.includes("Hard")));
  expect("the others use the house default", plan.filter(row => row.includes("Medium")).length === 3);
  await picture("plan");
  await commands.checkReport("speak", "{}");
  await until("Anna is heard in Blue", () => all('.tv-singer[data-heard="true"]').some(row => row.textContent.includes("Anna")));
  await picture("heard");
  press("Enter");
  await until("four lanes playing", () => party().stage.state === "Playing" && shownGame?.screen.song?.lanes.length === 4, 20_000);
  await sleep(9000); // Let the virtual ALSA device warning clear before the picture.
  const scores = shownGame?.screen.song?.lanes.map(lane => lane.score) ?? [];
  report.scores = scores;
  expect("only Blue scored from the generated voice", (scores[0] ?? 0) > 0 && scores.slice(1).every(score => score === 0));
  const lanes = shownGame?.screen.song?.lanes.map(({ info }) => [info.name, info.micName]) ?? [];
  report.lanes = lanes;
  for (const [name, mic] of pairs) expect(`${name} sings with ${mic}`, lanes.some(([n, m]) => n === name && m === mic));
  expect("no controls over the song", overTheSong().length === 0);
  await picture("lanes");
  await commands.checkReport("step-lanes", "{}");
  await sleep(900);
}
