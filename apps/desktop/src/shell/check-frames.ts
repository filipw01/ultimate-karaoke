/**
 * `--check-part frames` (tools/tv-check.sh with PART=frames): the owner's condition for the pages, "just make sure common
 * navigation don't disappear when changing pages". It goes through all five places and back, with the mouse and with the keys,
 * from the start screen, between songs and over a paused song, in both themes. At every refresh of the display during each
 * change it looks at the row, the foot and the ground: they are the same elements, in sight, where they were to the pixel, in
 * the same colours, and the page between them is not empty. Only the marked place may look different.
 */
import { type View, changeSettings, chooseLanguage, settings, view } from "../app-state";
import { commands } from "../bindings";
import { all, expect, frame, one, picture, press, problems, round, sleep, until } from "../check-tools";
import { rows, scanning } from "../library/state";
import { music, party } from "../party/state";
import { card } from "../sound/player";

const ORDER: View[] = ["sing", "songs", "sessions", "workshop", "settings"];
const placeButton = (place: View) => one(`.places [data-view="${place}"]`);

type Look = { of: Element; at: string; text: string; colours: string; marked: boolean };

/** Everything that has to stand still, by name. */
function looks(): Record<string, Look> {
  const found: Record<string, Look> = {};
  const add = (name: string, of: Element | null, marked = false) => {
    if (!of) return;
    const [box, style] = [of.getBoundingClientRect(), getComputedStyle(of)];
    let opacity = 1;
    for (let up = of.parentElement; up; up = up.parentElement) opacity *= Number(getComputedStyle(up).opacity);
    found[name] = {
      of,
      at: [box.x, box.y, box.width, box.height].map(round).join(" "),
      text: of.childElementCount ? "" : of.textContent,
      colours: [style.visibility, opacity, style.opacity, style.color, style.backgroundColor, style.backgroundImage, style.filter].join(" "),
      marked,
    };
  };
  add("the ground", one(".shell-ground"));
  add("the row", one(".places"));
  for (const place of ORDER) add(`the place ${place}`, placeButton(place), placeButton(place)?.ariaCurrent === "page");
  add("the foot", one(".foot"));
  all(".foot-music > *").forEach((part, i) => add(`the music's part ${i + 1}`, part));
  return found;
}

const isSeen = (element: Element) => {
  const box = element.getBoundingClientRect();
  return element.contains(document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2));
};

/** What is wrong in this frame, against the look before the change. */
function wrongNow(before: Record<string, Look>): string[] {
  const now = looks();
  const wrong: string[] = [];
  for (const [name, was] of Object.entries(before)) {
    const is = now[name];
    if (!is) wrong.push(`${name} is gone`);
    else if (is.of !== was.of) wrong.push(`${name} was made anew`);
    else if (is.at !== was.at) wrong.push(`${name} moved from ${was.at} to ${is.at}`);
    else if (is.text !== was.text) wrong.push(`${name} says "${is.text}"`);
    else if (is.colours !== was.colours && !is.marked && !was.marked) wrong.push(`${name} changed from ${was.colours} to ${is.colours}`);
  }
  for (const place of ORDER) if (placeButton(place) && !isSeen(placeButton(place)!)) wrong.push(`something lies over the place ${place}`);
  const page = one(".place");
  if (!page || !page.innerText.trim()) wrong.push("the page is empty");
  if (ORDER.filter((place) => placeButton(place)?.ariaCurrent === "page").length !== 1) wrong.push("not one place is marked");
  return wrong;
}

export async function framesSteps(report: Record<string, unknown>) {
  const gaps: number[] = [];
  const wrong = new Map<string, number>();
  let changes = 0;
  const slowest = { how: "", ms: 0 };

  async function change(to: View, how: string, act: () => void) {
    const before = looks();
    const title = music()?.song?.title;
    let isOver = false;
    const watched = (async () => {
      let last = await frame();
      while (!isOver) {
        const now = await frame();
        gaps.push(now - last);
        last = now;
        // The next song of the music has another title
        if (music()?.song?.title !== title) return;
        for (const what of wrongNow(before)) {
          const key = `${how}: ${what}`;
          wrong.set(key, (wrong.get(key) ?? 0) + 1);
        }
      }
    })();
    await frame();
    act();
    const start = performance.now();
    await until(`${how}: there`, () => view() === to, 3_000);
    // Long enough for what a page reads after it has come
    await sleep(350);
    expect(`${how}: the place is marked`, placeButton(to)?.ariaCurrent === "page");
    expect(`${how}: the focus stays on it`, document.activeElement === placeButton(to));
    isOver = true;
    await watched;
    changes++;
    const took = performance.now() - start;
    if (took > slowest.ms) Object.assign(slowest, { how, ms: round(took) });
    // What is known so far, should the time run out; and no walk goes on from a place it did not reach
    await commands.checkReport("progress", JSON.stringify({ how, changes, slowest, seconds: round(performance.now() / 1000), problems, wrong: [...wrong] }, null, 2));
    if (view() !== to) throw new Error(`${how}: still at ${view()}`);
  }

  /** There and back, first with the mouse, then with the arrows and Enter. */
  async function walk(where: string) {
    const way = [...ORDER.slice(1), ...ORDER.slice(0, -1).reverse()];
    for (const to of way) {
      await change(to, `${where}, mouse, ${view()} → ${to}`, () => {
        const button = placeButton(to);
        for (const type of ["pointerdown", "mousedown", "pointerup", "mouseup"]) button?.dispatchEvent(new MouseEvent(type, { bubbles: true, cancelable: true }));
        button?.click();
      });
    }
    for (const to of way) {
      await change(to, `${where}, keys, ${view()} → ${to}`, () => {
        press(ORDER.indexOf(to) > ORDER.indexOf(view()) ? "ArrowRight" : "ArrowLeft");
        press("Enter");
      });
    }
  }

  await until("songs are there", () => rows().length >= 41 && !scanning(), 90_000);
  await until("the evening is known", () => party().revision >= 0 && card() !== undefined && music() !== undefined);
  await chooseLanguage("en");
  await until("the shell is there", () => view() === "sing" && !!one(".tv-start") && ORDER.every((place) => placeButton(place)));
  if (!music()!.isEnabled) await commands.switchMusic(true);
  await until("the music has a title", () => !!one(".foot-song"));
  await sleep(500);
  const light = settings().lightTheme;
  for (const lightTheme of [false, true]) {
    await changeSettings({ lightTheme });
    await walk(`start, ${lightTheme ? "light" : "dark"}`);
  }

  await commands.enqueue(rows().find((song) => song.title === "Party song 35")!.id, null);
  await commands.enqueue(rows().find((song) => song.title === "Party song 36")!.id, null);
  await until("between songs, with the first one loaded", () => party().stage.state === "Loaded" && !!one(".tv-next") && !!card()?.canPlay, 20_000);
  await sleep(800);
  await walk("between songs, light");
  await picture("frames-between");

  await commands.transport("Play");
  await until("it is sung", () => party().stage.state === "Playing", 15_000);
  await sleep(300);
  expect("the shell is away while it is sung", all(".places, .foot, .shell-ground").every((part) => getComputedStyle(part).visibility === "hidden"));
  press("Escape");
  await until("paused, with the row and the foot", () => !!one(".tv-pause") && getComputedStyle(one(".places")!).visibility === "visible");
  await sleep(300);
  await walk("paused, light");
  await picture("frames-paused");
  press("Escape");
  await until("Esc goes on with the song", () => party().stage.state === "Playing" && getComputedStyle(one(".places")!).visibility === "hidden");
  await changeSettings({ lightTheme: light });

  report.changes = changes;
  report.slowest = slowest;
  report.frames = gaps.length;
  report.longestGapMs = round(Math.max(...gaps));
  report.framesPerSecond = round((1000 * gaps.length) / gaps.reduce((a, b) => a + b, 0));
  // Fewer looks than refreshes would be no proof
  expect("it looked at every refresh", Number(report.framesPerSecond) > 50);
  report.wrongFrames = [...wrong.values()].reduce((a, b) => a + b, 0);
  problems.push(...[...wrong].slice(0, 40).map(([what, count]) => `${what} (${count} frames)`));
}
