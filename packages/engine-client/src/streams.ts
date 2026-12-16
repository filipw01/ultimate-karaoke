/** Ends a stream. For a YouTube download this also cancels it: the engine stops when the connection closes. */
export type StopStream = () => void;

export interface StreamOptions<E> {
  onEvent: (event: E) => void;
  /** The stream is over with such an event. */
  isLast: (event: E) => boolean;
  /** The event given to `onEvent` when the connection breaks before that. */
  lost: E;
}

/** Follows a server-sent-event stream of JSON messages until its last event. It never reconnects: opening one of these
 * addresses again would start the work again. Messages that aren't JSON are skipped. */
export function openStream<E>(url: string, { onEvent, isLast, lost }: StreamOptions<E>): StopStream {
  const source = new EventSource(url);
  source.onmessage = (message: MessageEvent<string>) => {
    const event = parse<E>(message.data);
    if (event === undefined) return;
    // First: the server closes the connection now, which isn't a lost connection
    if (isLast(event)) source.close();
    onEvent(event);
  };
  source.onerror = () => {
    source.close();
    onEvent(lost);
  };
  return () => source.close();
}

function parse<E>(json: string): E | undefined {
  try {
    return JSON.parse(json) as E;
  } catch {
    return undefined;
  }
}
