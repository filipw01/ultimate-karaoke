/** CHECK_PART=room, in the private four-receiver house. */
import { MIC_COLORS, MIC_MARKS, PAGES } from "../../../../packages/sofa/src/settings-host";
import { changeSettings, chooseLanguage, panel, setPanel, settings, view } from "../app-state";
import { all, checkThemes, click, expect, picture, press, until } from "../check-tools";
import { party } from "../party/state";
import { audio } from "../sound/audio";
import { t } from "../texts";

export async function roomSteps() {
  for (const language of ["en", "pl"]) {
    await chooseLanguage(language);
    await until("TV gear", () => !!document.querySelector(".tv-gear"));
    await picture(language + "-start");
    click(".row-button");
    await picture(language + "-row");
    click('.view-row [data-view="songs"]');
    await until("catalog", () => !!document.querySelector(".uks-songs .records [role=row]"));
    await checkThemes(language + "-songs", ".uks-songs");
    await picture(language + "-catalog");
    press("i");
    await until("details", () => !!document.querySelector(".uks-songs dialog .facts"));
    await picture(language + "-details");
    const light = settings().lightTheme;
    await changeSettings({ lightTheme: !light });
    await picture(language + "-details-" + (light ? "dark" : "light"));
    await changeSettings({ lightTheme: light });
    click(".uks-songs dialog .close");
    setPanel("Sessions");
    await until("singing sessions", () => panel() === "Sessions" && !!document.querySelector("section.popover"));
    await picture(language + "-sessions");
    // Who sings at which microphone is set with the microphones and on the phones, not here as "Player 1" (D22)
    expect("only the session's name is typed in the singing sessions panel", document.querySelectorAll("section.popover input").length <= 1);
    setPanel(undefined);
    press("q");
    await until("choose singers", () => !!document.querySelector(".uks-songs dialog footer .go"));
    await picture(language + "-choose");
    click(".uks-songs dialog .close");
    click(".row-button");
    click('.view-row [data-view="sing"]');
    await until("TV returns", () => !!document.querySelector(".tv-gear"));
    click(".tv-gear");
    const nav = () => all(".uks-window nav button");
    await until("eleven settings pages", () => nav().length === PAGES.length);
    await until("four meters", () => audio()?.input.players.filter((p) => p.open).length === 4);
    for (const [i, name] of PAGES.entries()) {
      click(nav()[i], name);
      await until(name, () => nav()[i]?.getAttribute("aria-current") === "page");
      if (name === "microphones") {
        const test = (key: "mics.test" | "mics.test_stop") => all(".uks-pane button").find((b) => b.textContent === t(key));
        click(test("mics.test"), "listen to one microphone");
        await until("one microphone is heard", () => !!test("mics.test_stop"));
        click(test("mics.test_stop"), "stop listening");
        await until("all meters silent", () => !!test("mics.test"));
        await changeBadge(language === "en" ? "Sky" : "Niebo", language === "en" ? "violet" : "orange");
        await switchSetting("mics.ask_name");
      }
      if (name === "sound") {
        await switchSetting("sound.hold_picture");
        const before = audio()!.output.latencyMs;
        const slider = all('[role="slider"]').find((el) => el.getAttribute("aria-label") === t("sound.latency"))!;
        slider.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true }));
        await until("TV delay changed", () => audio()!.output.latencyMs > before);
      }
      expect(name + " is visible", !!document.querySelector(".uks-pane .uks-head h3"));
      await picture(language + "-" + name);
    }
    press("Escape");
    await until("back to Sing", () => view() === "sing");
  }
}

async function switchSetting(key: "mics.ask_name" | "sound.hold_picture") {
  const button = () => all('[role="switch"]').find((el) => el.ariaLabel === t(key));
  const before = button()?.getAttribute("aria-checked");
  click(button(), key);
  await until(key, () => button()?.getAttribute("aria-checked") === String(before !== "true"));
}

export async function changeBadge(label: string, color: "violet" | "orange") {
  const input = document.querySelector<HTMLInputElement>(".uks-fields input.uks-input")!;
  input.value = label;
  input.dispatchEvent(new Event("change", { bubbles: true }));
  await until("saved microphone name", () => party().floor.mics[0]?.label === label);
  const choices = () => all(".uks-swatches");
  click(choices()[0]?.querySelectorAll("button")[MIC_COLORS.indexOf(color)], "colour");
  await until("saved colour", () => party().players[0]?.color === color);
  for (const mark of ["plain", "striped"] as const) {
    click(choices()[1]?.querySelectorAll("button")[MIC_MARKS.indexOf(mark)], mark);
    await until("saved mark", () => party().players[0]?.mark === mark);
  }
}
