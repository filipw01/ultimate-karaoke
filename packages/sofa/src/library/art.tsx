import { Show, createMemo } from 'solid-js';
import type { SongRow } from './host.ts';
import type { PlaceHost } from './place-host.ts';

/** Two colours of its own for a song without a picture. */
const colours = (song: SongRow) => {
  let hash = 7;
  for (const letter of song.title + song.artist) hash = (hash * 31 + letter.charCodeAt(0)) % 360;
  return `linear-gradient(135deg, hsl(${hash} 70% 60%), hsl(${(hash + 70) % 360} 60% 30%))`;
};

export function Art(props: { host: PlaceHost; song: SongRow; stands: boolean }) {
  // Of a song of USDB YouTube would be asked, for every row that goes by
  const id = () => (props.song.chart ? props.song.id : undefined);
  return (
    <span class="ukp-art" style={{ background: colours(props.song) }}>
      <Show when={id()} keyed>
        {one => {
          const wanted = createMemo<boolean>(before => before || props.stands);
          return <Show when={wanted()}><img alt="" decoding="async" draggable="false" src={props.host.pictureOf(one)} onError={event => event.currentTarget.remove()} /></Show>;
        }}
      </Show>
    </span>
  );
}
