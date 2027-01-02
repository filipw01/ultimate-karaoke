import { languageRank } from "@uk/editor/languages";

/** The languages the engine's lyrics tools know (Whisper's list). */
const CODES = [
  "af", "sq", "am", "ar", "hy", "az", "ba", "eu", "be", "bn", "bs", "br", "bg", "ca", "zh", "hr", "cs", "da", "nl",
  "en", "et", "fo", "fi", "fr", "gl", "ka", "de", "el", "gu", "ht", "ha", "haw", "he", "hi", "hu", "is", "id", "it",
  "ja", "jw", "kn", "kk", "km", "ko", "lo", "la", "lv", "ln", "lt", "lb", "mk", "mg", "ms", "ml", "mt", "mi", "mr",
  "mn", "my", "ne", "no", "nn", "oc", "ps", "fa", "pl", "pt", "pa", "ro", "ru", "sa", "sr", "sn", "sd", "si", "sk",
  "sl", "so", "es", "su", "sw", "sv", "tl", "tg", "ta", "tt", "te", "th", "bo", "tr", "tk", "uk", "ur", "uz", "vi",
  "cy", "yi", "yo",
];

/** Whisper writes Javanese in its own way. */
const STANDARD: Record<string, string> = { jw: "jv" };

/** By name, in the interface's language; that one and English come first. */
export function languageOptions(language: string): { value: string; label: string }[] {
  const names = new Intl.DisplayNames([language], { type: "language" });
  const upper = (name: string) => name.slice(0, 1).toLocaleUpperCase(language) + name.slice(1);
  return CODES.map((code) => ({ value: code, label: upper(names.of(STANDARD[code] ?? code) ?? code) }))
    .toSorted((a, b) => languageRank(a.value, language) - languageRank(b.value, language) || a.label.localeCompare(b.label, language));
}

export const isSongLanguage = (code: string) => CODES.includes(code);
