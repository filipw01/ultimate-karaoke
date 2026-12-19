/** Placeholders of the language files, as .NET writes them: `{0}`, `{0:N0}` (28,804), `{1:F1}`, `{0:0.#}`, `{0:d MMM, HH:mm}`. */

// Not from the package's index, which brings its components along: the tests run without them
import { formatTime } from "../../../packages/dj-panels/src/format.ts";

export type TextArg = string | number;

export function fill(template: string, args: readonly TextArg[], locale = "en"): string {
  return template.replace(/\{\{|\}\}|\{(\d+)(?::([^}]*))?\}/g, (whole, index?: string, format?: string) => {
    if (whole === "{{") return "{";
    if (whole === "}}") return "}";
    const arg = args[Number(index)];
    // A placeholder without its value stays visible: it must never break a text
    if (arg === undefined) return whole;
    return typeof arg === "number" ? formatNumber(arg, format ?? "", locale) : arg;
  });
}

function formatNumber(value: number, format: string, locale: string): string {
  const time = formatTime(value, format, locale);
  if (time !== null) return time;
  const fixed = (min: number, max: number, useGrouping: boolean) =>
    value.toLocaleString(locale, { minimumFractionDigits: min, maximumFractionDigits: max, useGrouping, numberingSystem: "latn" });
  const digits = Number(format.slice(1) || 2);
  if (/^n\d*$/i.test(format)) return fixed(digits, digits, true);
  if (/^f\d*$/i.test(format)) return fixed(digits, digits, false);
  const pattern = /^0(?:\.(0*)(#*))?$/.exec(format);
  if (pattern) {
    const always = pattern[1]?.length ?? 0;
    return fixed(always, always + (pattern[2]?.length ?? 0), false);
  }
  return String(value);
}

/** 83.4 → "1:23" */
export function minutes(seconds: number): string {
  const whole = Math.floor(Math.max(0, seconds));
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, "0")}`;
}

export function songsReady(count:number,language:string) {
  switch(new Intl.PluralRules(language).select(count)) {
    case "one": return "tv.songs_one";
    case "few": return "tv.songs_few";
    default: return "tv.songs_ready";
  }
}
