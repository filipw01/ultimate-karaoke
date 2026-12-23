/**
 * A moment or a length in the .NET formats of the language files: `d MMM yyyy, HH:mm`, `dddd, d MMMM`, `HH:mm` for ms since 1970, `m\:ss` for seconds.
 * null: it is a format for other numbers. The app's `t` uses it, so the panels hand over numbers and each language says how they look.
 */
export function formatTime(value: number, format: string, locale: string): string | null {
  if (format === 'm\\:ss') {
    const seconds = Math.floor(Math.max(0, value));
    return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`;
  }
  if (!/^(?:(?:yyyy|MMMM|MMM|HH|mm|dddd|d)[ ,:./-]*)+$/.test(format)) return null;
  const at = new Date(value);
  const two = (number: number) => String(number).padStart(2, '0');
  const parts: Readonly<Record<string, () => string>> = {
    yyyy: () => String(at.getFullYear()),
    // With the day, or Polish would name the month as on a calendar's page: "grudzień", not "grudnia"
    MMMM: () => new Intl.DateTimeFormat(locale, { day: 'numeric', month: 'long' }).formatToParts(at).find(part => part.type === 'month')!.value,
    MMM: () => at.toLocaleString(locale, { month: 'short' }),
    HH: () => two(at.getHours()),
    mm: () => two(at.getMinutes()),
    dddd: () => at.toLocaleString(locale, { weekday: 'long' }),
    d: () => String(at.getDate()),
  };
  const text = format.replace(/yyyy|MMMM|MMM|HH|mm|dddd|d/g, part => parts[part]!());
  return format.startsWith('dddd') ? text.charAt(0).toLocaleUpperCase(locale) + text.slice(1) : text;
}
