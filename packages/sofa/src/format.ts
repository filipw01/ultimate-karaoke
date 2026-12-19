/**
 * A moment or a length in the .NET formats of the language files: `d MMM yyyy, HH:mm`, `d MMM`, `HH:mm` for ms since 1970, `m\:ss` for seconds.
 * null: it is a format for other numbers. The app's `t` uses it, so the panels hand over numbers and each language says how they look.
 */
export function formatTime(value: number, format: string, locale: string): string | null {
  if (format === 'm\\:ss') {
    const seconds = Math.floor(Math.max(0, value));
    return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`;
  }
  if (!/^(?:(?:yyyy|MMM|HH|mm|d)[ ,:./-]*)+$/.test(format)) return null;
  const at = new Date(value);
  const two = (number: number) => String(number).padStart(2, '0');
  const parts: Readonly<Record<string, () => string>> = {
    yyyy: () => String(at.getFullYear()),
    MMM: () => at.toLocaleString(locale, { month: 'short' }),
    HH: () => two(at.getHours()),
    mm: () => two(at.getMinutes()),
    d: () => String(at.getDate()),
  };
  return format.replace(/yyyy|MMM|HH|mm|d/g, part => parts[part]!());
}
