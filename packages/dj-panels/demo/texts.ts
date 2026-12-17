import { formatTime } from '../src/format.ts';
import type { TextArg } from '../src/texts.ts';

/** As the app's `t` fills a text: `{0}`, `{0:N0}` and the dates. */
export const fill = (text: string, args: readonly TextArg[], language: string): string => text.replace(/\{(\d)(?::([^}]*))?\}/g, (_, i, format?: string) => {
  const arg = args[i]!;
  if (typeof arg === 'string' || !format) return String(arg);
  return formatTime(arg, format, language) ?? arg.toLocaleString(language, { maximumFractionDigits: 0 });
});
