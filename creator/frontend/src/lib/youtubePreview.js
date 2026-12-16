/** Previews of YouTube search results (YouTubeSearch.svelte): one plays at a time, in every search on the page. */

/** "Loading preview…" adds a note when it takes longer than this. */
export const SLOW_PREVIEW_MS = 6000;

let stopCurrent = null;

/**
 * Start a preview: the one playing (in this search or another) is stopped by calling its `stop`. Returns a function
 * to call when this preview ends by itself, so its `stop` isn't called later.
 */
export function claimPreview(stop) {
  const previous = stopCurrent;
  stopCurrent = stop;
  if (previous && previous !== stop) previous();
  return () => {
    if (stopCurrent === stop) stopCurrent = null;
  };
}

/**
 * What to tell the user when getting the preview ready failed. The backend's own reasons (HTTP 400: private video,
 * not available in your country, …) are already plain words; a failed connection or a server error isn't.
 */
export function previewErrorText(error) {
  const found = /^API error 400: (.+)$/s.exec(error?.message || '');
  return found ? found[1] : "Couldn't load the preview. Try again, or open the video on YouTube.";
}

/** What to tell the user when the <video> element fails, from its MediaError. */
export function playbackError(error) {
  switch (error?.code) {
    case 2: // MEDIA_ERR_NETWORK
      return 'The preview stopped loading. Check your internet connection and try again.';
    case 3: // MEDIA_ERR_DECODE
    case 4: // MEDIA_ERR_SRC_NOT_SUPPORTED: also when the backend couldn't get the video
      return "This video can't be played in the app.";
    default:
      return 'The preview stopped. Try again.';
  }
}
