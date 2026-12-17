/** The Rust side finds the picture of this song; Windows spells such addresses in its own way. */
export const pictureOf = (songId: string) =>
  `${navigator.userAgent.includes("Windows") ? "http://picture.localhost" : "picture://localhost"}/${encodeURIComponent(songId)}`;
