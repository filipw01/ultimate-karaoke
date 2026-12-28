/**
 * The cover of the song that is next. The pattern lies below and the song's own picture over it once it has loaded: the
 * square keeps its size, so a late or missing cover moves nothing. A picture too small to fill it stands in the middle of
 * its own colours.
 */
import { Show, createSignal } from "solid-js";
import { coverOf } from "../library/picture";
import { fitOf, patternOf } from "./cover-look";

export function Cover(props: { songId: string | undefined; title: string; artist: string }) {
  const [loaded, setLoaded] = createSignal<{ url: string; width: number; height: number }>();
  const address = () => (props.songId === undefined ? undefined : coverOf(props.songId));
  const own = () => {
    const now = loaded();
    return now && now.url === address() ? now : undefined;
  };
  const pattern = () => patternOf(props.title, props.artist);
  const fit = () => {
    const picture = own();
    return picture && fitOf(picture.width, picture.height);
  };
  return (
    <div class="tv-cover" aria-hidden="true" data-initials={pattern().initials} style={{ "--h": pattern().hue, "--x": pattern().x, "--y": pattern().y }}>
      <Show when={own()}>{(picture) => <div class="tv-cover-wash" style={{ "background-image": `url("${picture().url}")` }} />}</Show>
      <Show when={address()}>
        {(url) => (
          <img
            src={url()}
            alt=""
            data-own={own() ? "true" : "false"}
            data-square={fit()?.isSquare ? "true" : "false"}
            style={fit() ? { "--ratio": fit()!.ratio, "--most": `${fit()!.mostWide}px` } : undefined}
            onLoad={(event) => {
              const image = event.currentTarget;
              setLoaded({ url: image.getAttribute("src")!, width: image.naturalWidth, height: image.naturalHeight });
            }}
            onError={() => setLoaded(undefined)}
          />
        )}
      </Show>
    </div>
  );
}
