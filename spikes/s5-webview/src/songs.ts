export type Song = {
  id: number;
  title: string;
  artist: string;
  album: string;
  year: number;
  bpm: number;
  language: string;
  draft: boolean;
  /** Lower case without accents, for the search. */
  haystack: string;
};

const WORDS = "love night fire heart rain summer dance river shadow light blue road home dream gold stars city ocean angel storm Żółta łódź Über Straße niño corazón été garçon".split(" ");
const OTHER = ["夜に駆ける", "さくら", "तुम ही हो", "दिल से", "รักเธอ", "คืนนี้", "Ночь", "Кукушка", "달빛", "봄날"];
const LANGUAGES = ["English", "Polish", "German", "Spanish", "Japanese", "Hindi", "Thai", "Korean"];

// Letters that Unicode does not split into a base letter and an accent
const LETTERS: Record<string, string> = { ł: "l", ø: "o", đ: "d", ß: "ss", æ: "ae", œ: "oe", ı: "i" };
export const fold = (s: string) =>
  s.toLowerCase().normalize("NFD").replace(/\p{Mn}/gu, "").replace(/[łøđßæœı]/g, (c) => LETTERS[c]!);

/** The same made-up songs every time. */
export function makeSongs(count: number): Song[] {
  let seed = 42;
  const random = (n: number) => {
    seed = (Math.imul(seed, 1103515245) + 12345) & 0x7fffffff;
    return (seed >> 8) % n;
  };
  const words = (n: number) => Array.from({ length: n }, () => WORDS[random(WORDS.length)]).join(" ");
  return Array.from({ length: count }, (_, id) => {
    const title = random(8) === 0 ? `${OTHER[random(OTHER.length)]} ${id}` : `${words(1 + random(4))} ${id}`;
    const artist = `${words(1 + random(2))} ${random(2000)}`;
    const album = words(2);
    return {
      id, title, artist, album,
      year: 1960 + random(66), bpm: 60 + random(340) / 2,
      language: LANGUAGES[random(LANGUAGES.length)]!, draft: random(20) === 0,
      haystack: fold(`${title} ${artist} ${album}`),
    };
  });
}
