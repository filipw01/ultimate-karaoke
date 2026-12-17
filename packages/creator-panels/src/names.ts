/** Artist and title of a song that has only a file name so far. The user sees and corrects them. After the engine's `song_details.py`. */
export interface Names {
  readonly artist: string;
  readonly title: string;
}

const LABEL = /\s*[([](?:official|lyrics?|audio|video|visuali[sz]er|hd|hq|4k|remaster(?:ed)?|mv|m\/v)\b[^)\]]*[)\]]/gi;
const STEM = /\s*[([](?:vocals?|voc|instrumental|instr|karaoke|acapella|a cappella)[)\]]\s*$/i;

/** "01 - Artist - Title (Official Video).mp3", "Artist - Title [Vocals].wav". Without an artist in it: "". */
export function namesOf(fileName: string): Names {
  const stem = fileName.replace(/\.[^.]*$/, '').replaceAll('_', ' ').replace(/^\s*\d{1,3}\s*[-.]\s*/, '').replace(STEM, '').replace(LABEL, '').trim();
  const [, artist = '', title = stem] = /^(.+?)\s+[-–—]\s+(.+)$/.exec(stem) ?? [];
  return { artist: artist.trim(), title: title.trim() };
}
