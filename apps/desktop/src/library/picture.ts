/** The Rust side finds the pictures of a song; Windows spells such addresses in its own way. */
const host = () => (navigator.userAgent.includes("Windows") ? "http://picture.localhost" : "picture://localhost");

export const pictureOf = (songId: string) => `${host()}/${encodeURIComponent(songId)}`;

/** The song's own cover file and nothing else; a song without one has no such picture. */
export const coverOf = (songId: string) => `${host()}/cover/${encodeURIComponent(songId)}`;

/** The video file the song's chart names, from its own folder. */
export const videoOf = (songId: string) => `${host()}/video/${encodeURIComponent(songId)}`;
