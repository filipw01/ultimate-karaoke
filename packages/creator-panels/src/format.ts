const UNITS = ['byte', 'kilobyte', 'megabyte', 'gigabyte', 'terabyte'] as const;

/** Bytes in the unit people read: "84 MB", "1.6 GB", in the writing of the language. */
export function size(bytes: number, language: string): string {
  let value = Math.max(0, bytes);
  let unit = 0;
  while (value >= 999.5 && unit < UNITS.length - 1) {
    value /= 1000;
    unit++;
  }
  return new Intl.NumberFormat(language, { style: 'unit', unit: UNITS[unit]!, maximumFractionDigits: unit > 2 ? 1 : 0 }).format(value);
}

/** The day and the time of a moment in Unix seconds. */
export const moment = (atSec: number, language: string): string => new Intl.DateTimeFormat(language, { dateStyle: 'medium', timeStyle: 'short' }).format(atSec * 1000);

/** The last part of a path, of Windows too. */
export const fileName = (path: string): string => path.split(/[\\/]/).pop() || path;
