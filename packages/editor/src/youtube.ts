/** The video's id in what stands in the address field, as `uk_core::songs::youtube_id` finds it; null: none is in it. */
export function youTubeId(address: string): string | null {
  const text = address.trim();
  return /(?:[?&]v=|youtu\.be\/|youtube\.com\/(?:embed|shorts)\/)([\w-]{11})/.exec(text)?.[1] ?? /^[\w-]{11}$/.exec(text)?.[0] ?? null;
}
