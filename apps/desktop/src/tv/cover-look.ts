/**
 * The pattern of a song without a cover, as the phone page draws it (crates/uk-songbook/pages/sofa/songs.js): the same song
 * has the same colour, rings and initials on both. `test/cover.test.ts` holds the two together.
 */
const HUES = [18, 345, 312, 282, 255, 215, 190, 165, 42];

function hueOf(artist: string) {
  let sum = 0;
  for (let i = 0; i < artist.length; i++) sum += artist.charCodeAt(i) * (i + 3);
  return HUES[sum % HUES.length]!;
}

function initialsOf(artist: string) {
  const words = artist.split(/[^\p{L}\p{N}]+/u).filter(Boolean);
  return ((words[0]?.[0] || "♪") + (words[1]?.[0] || "")).toUpperCase();
}

export function patternOf(title: string, artist: string) {
  let corner = 0;
  for (const letter of title) corner += letter.charCodeAt(0);
  return { hue: hueOf(artist), x: corner % 4 % 2 ? "0%" : "100%", y: corner % 4 > 1 ? "100%" : "0%", initials: initialsOf(artist) };
}

/** How the picture stands in the square: whole, at most twice its own size. Nearly square fills it. */
export function fitOf(width: number, height: number) {
  const ratio = width / height;
  const isSquare = Math.abs(ratio - 1) <= 0.02;
  return { ratio: isSquare ? 1 : ratio, mostWide: 2 * width, isSquare };
}
