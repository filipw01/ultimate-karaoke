/** CHECK_PART=eight tools/song-check.sh: microphones 5 to 8 are added in the settings, and eight sing a duet, five to three. tools/eight-phone.py is the phone and all voices. */
import { chooseLanguage } from "../app-state";
import { commands } from "../bindings";
import { all, click, expect, one, overTheSong, picture, press, sleep, until, toPlace } from "../check-tools";
import { gameReport } from "../game/check-game";
import { shownGame } from "../game/game";
import { rows, scanning } from "../library/state";
import { party } from "../party/state";
import { audio } from "../sound/audio";

const VOICES = [0, 0, 0, 0, 0, 1, 1, 1];

export async function eightSteps(report: Record<string, unknown>) {
  await until("the generated song is indexed", () => rows().length === 1 && !scanning());
  await chooseLanguage("en");
  await until("four usable microphones", () => all('.tv-mic[data-usable="true"]').length === 4);
  await toPlace("settings");
  for (const id of [5, 6, 7, 8]) {
    const add = () => all<HTMLButtonElement>(".uks-pane button").find((one) => one.textContent === "Add a microphone");
    await until(`there is a way to microphone ${id}`, () => !!add());
    click(add(), "Add a microphone");
    await until(`microphone ${id} is chosen in the table`, () => all(".uks-mics .uks-row:not(.head)").length === id && !!one(".uks-row.sel")?.textContent.includes(`${id}`));
    expect(`no other before ${id} has a device`, !add());
    await commands.setMic(id, { deviceId: `uk_check_mic${id}`, side: "Mono" });
    await until(`microphone ${id} is open`, () => audio()?.input.players.find((player) => player.id === id)?.mic?.deviceId === `uk_check_mic${id}`);
  }
  await sleep(500);
  expect("eight is all", !all(".uks-pane button").some((one) => one.textContent === "Add a microphone"));
  await picture("settings");
  press("Escape");
  await toPlace("sing");
  await until("eight usable microphones", () => all('.tv-mic[data-usable="true"]').length === 8);
  await picture("mics");
  await commands.setSongbookPort(18975);
  await commands.switchSongbook("Pin", false);
  await commands.switchSongbook("Running", true);
  await commands.checkReport("join", "{}");

  await until("eight seats before the song", () => party().stage.state === "Loaded" && all(".tv-seat").length === 8, 20_000);
  report.seats = all(".tv-seat").map((seat) => seat.textContent);
  expect("two voices", all(".tv-voice").length === 2);
  expect("five stand with the upper words and three with the lower: nobody on the other side", all(".tv-seats").map((side) => side.children.length).join() === "5,3");
  await picture("plan");
  await commands.checkReport("speak", "{}");
  await until("all are heard and it starts by itself", () => ["Countdown", "Playing"].includes(party().stage.state), 20_000);
  await until("eight lanes", () => party().stage.state === "Playing" && shownGame?.screen.song?.lanes.length === 8, 20_000);
  await commands.checkReport("sing", "{}");
  await sleep(4000);
  await picture("early");
  await sleep(5000);
  report.drawing = gameReport(5);
  expect("no controls over the song", overTheSong().length === 0);
  await picture("lanes");
  await commands.checkReport("step-lanes", "{}");
  const lanes = shownGame?.screen.song?.lanes ?? [];
  report.lanes = lanes.map(({ info, score }) => [info.name, info.micName, info.color, score]);
  expect("in the order of the microphones", lanes.map(({ info }) => info.playerId).join() === "1,2,3,4,5,6,7,8");
  expect("every microphone scores", lanes.every(({ score }) => score > 0));
  await until("the result", () => party().stage.state === "Score" && shownGame?.screen.score?.rows.length === 8, 35_000);
  await sleep(4500);
  report.result = shownGame?.screen.score;
  await picture("scores");
  await chooseLanguage("pl");
  await sleep(300);
  await picture("scores-pl");
  expect("five sang the upper words", shownGame?.screen.score?.rows.filter((row) => row.voiceName === "Upper").length === VOICES.filter((voice) => voice === 0).length);
}
