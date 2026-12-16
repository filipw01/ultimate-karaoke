import { createServer } from 'node:http';
import type { IncomingHttpHeaders, ServerResponse } from 'node:http';
import type { AddressInfo } from 'node:net';
import { after } from 'node:test';

export interface Received {
  method: string;
  /** With the query. */
  path: string;
  headers: IncomingHttpHeaders;
  body: string;
}

export type Answer = (request: Received, response: ServerResponse) => void;

/** A small server in the engine's place: one answer per "METHOD /path" (without the query), and what it was asked. */
export async function fakeEngine(answers: Record<string, Answer | object>) {
  const received: Received[] = [];
  const server = createServer(async (request, response) => {
    const chunks: Buffer[] = [];
    for await (const chunk of request) chunks.push(chunk as Buffer);
    const { method = '', url: path = '', headers } = request;
    const asked = { method, path, headers, body: Buffer.concat(chunks).toString() };
    received.push(asked);
    const answer = answers[`${method} ${path.split('?')[0]}`];
    if (typeof answer === 'function') (answer as Answer)(asked, response);
    else json(response, answer ? 200 : 404, answer ?? { detail: 'Not Found' });
  });
  await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
  const close = () => new Promise<void>((resolve) => {
    server.close(() => resolve());
    server.closeAllConnections();
  });
  after(close);
  return { baseUrl: `http://127.0.0.1:${(server.address() as AddressInfo).port}/api`, received, close };
}

export function json(response: ServerResponse, status: number, body: object) {
  response.writeHead(status, { 'Content-Type': 'application/json' }).end(JSON.stringify(body));
}

/** An event stream of these messages (text is sent as it is), then its end, unless `open`. */
export function stream(events: (object | string)[], { open = false } = {}): Answer {
  return (_, response) => {
    response.writeHead(200, { 'Content-Type': 'text/event-stream' });
    for (const event of events) response.write(`data: ${typeof event === 'string' ? event : JSON.stringify(event)}\n\n`);
    if (!open) response.end();
  };
}

/** The form a request carried: its texts, and its files as [name, type, content]. */
export async function formOf({ headers, body }: Received) {
  const data = await new Response(body, { headers: { 'Content-Type': headers['content-type']! } }).formData();
  const fields: Record<string, string | string[]> = {};
  for (const [name, value] of data) {
    fields[name] = typeof value === 'string' ? value : [value.name, value.type, await value.text()];
  }
  return fields;
}

/** Waits until `ready` is true; fails after two seconds. */
export async function until(ready: () => boolean) {
  for (let waited = 0; !ready(); waited += 5) {
    if (waited > 2000) throw new Error('Nothing happened for two seconds');
    await pause(5);
  }
}

export const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
