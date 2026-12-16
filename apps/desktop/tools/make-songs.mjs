// Writes a folder of invented songs, to see how the library behaves when it is large.
// node tools/make-songs.mjs <folder> <count>
import { mkdirSync, writeFileSync } from "node:fs";

const [folder, count] = [process.argv[2], Number(process.argv[3])];
if (!folder || !count) throw new Error("usage: make-songs.mjs <folder> <count>");

let seed = 7;
const random = (n) => (seed = (seed * 48271) % 2147483647) % n;
const pick = (list) => list[random(list.length)];
const WORDS = "Love Night Heart Dancing Fire Żółta Łódź Élan Café Über Morgen Queen River Summer Rain Dream Golden Street Baby Sky".split(" ");
const LANGUAGES = ["English", "English", "English", "German", "French", "Polish", "Spanish", "Italian", "Japanese", "English, French"];
const GENRES = ["Pop", "Rock", "Pop, Rock", "Schlager", "Metal", "R&B/Soul", "Musical", ""];
const words = (n) => Array.from({ length: n }, () => pick(WORDS)).join(" ");

for (let i = 0; i < count; i++) {
  const [artist, title] = [`The ${words(1 + random(2))} ${random(400)}`, words(1 + random(4))];
  const dir = `${folder}/${String(i % 100).padStart(2, "0")}/${artist} - ${title} ${i}`;
  mkdirSync(dir, { recursive: true });
  const genre = pick(GENRES);
  writeFileSync(
    `${dir}/song.txt`,
    `#TITLE:${title}\n#ARTIST:${artist}\n#LANGUAGE:${pick(LANGUAGES)}\n${genre && `#GENRE:${genre}\n`}#YEAR:${1960 + random(66)}\n` +
      `#CREATOR:made up\n#MP3:song.mp3\n${random(3) ? "" : "#VIDEO:song.mp4\n"}${random(20) ? "" : "#TAGS:Draft\n"}` +
      `#BPM:${200 + random(200)}\n#GAP:1000\n: 0 4 0 la\n- 6\n${random(15) ? "" : "P2\n: 0 4 3 lo\n"}E\n`,
  );
}
console.log(`${count} songs in ${folder}`);
