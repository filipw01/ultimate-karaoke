/** CHECK_PART=room, in the private four-receiver house. */
import { PAGES } from "../../../../packages/sofa/src/settings-host";
import { chooseLanguage, view } from "../app-state";
import { all, checkThemes, click, expect, picture, press, until } from "../check-tools";
import { audio } from "../sound/audio";
import { t } from "../texts";

export async function roomSteps() {
  for (const language of ["en", "pl"]) {
    await chooseLanguage(language);
    await until("TV gear", () => !!document.querySelector(".tv-gear"));
    click(".row-button");
    await picture(language + "-row");
    click('.view-row [data-view="songs"]');
    await until("catalog", () => !!document.querySelector(".uks-songs .records [role=row]"));
    await checkThemes(language + "-songs", ".uks-songs");
    await picture(language + "-catalog");
    press("i");
    await until("details", () => !!document.querySelector(".uks-songs dialog .facts"));
    await picture(language + "-details");
    click(".uks-songs dialog .close");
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
        const input = document.querySelector<HTMLInputElement>(".uks-input")!;
        const label = language === "en" ? "Sky" : "Niebo";
        input.value = label;
        input.dispatchEvent(new Event("change", { bubbles: true }));
        await until("saved microphone name", () => all(".uks-name").some((e) => e.textContent.includes(label)));
      }
      if (name === "sound") {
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
