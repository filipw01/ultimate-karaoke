/** Ends a stream. For a YouTube download this also cancels it: the engine stops when the connection closes. */
export type StopStream = () => void;

export interface StreamOptions<E> {
  onEvent: (event: E) => void;
  /** The event given to `onEvent` when the connection breaks. */
  lost: E;
  /** The stream is over after such an event. Without it only `stop` or the server ends the stream: a server that ends
   * it after its last event then gives `lost` too, unless `stop` is called on that event. */
  isLast?: (event: E) => boolean;
}

/** Follows a server-sent-event stream of JSON messages. It never reconnects: opening one of these addresses again would
 * start the work again. Messages that aren't JSON are skipped. */
export function openStream<E>(url: string, { onEvent, lost, isLast }: StreamOptions<E>): StopStream {
  const source = new EventSource(url);
  source.onmessage = (message: MessageEvent<string>) => {
    try {
      const event = JSON.parse(message.data) as E;
      onEvent(event);
      if (isLast?.(event)) source.close();
    } catch { /* as before: neither an unreadable message nor a failing handler ends the stream */ }
  };
  source.onerror = () => {
    onEvent(lost);
    source.close();
  };
  return () => source.close();
}
