import type { EngineDownload } from './types.ts';

/** Where the client writes what it does: `console`, or the app's own log. */
export interface EngineLog {
  log(...data: unknown[]): void;
  error(...data: unknown[]): void;
}

export interface EngineOptions {
  /** The API's address with `/api`: "http://127.0.0.1:8001/api". Use the IPv4 address: the engine listens only there. */
  baseUrl: string;
  /** For addresses of audio and pictures, if they need another one (a development proxy). */
  mediaBaseUrl?: string;
  /** Default: `console`. `null` for silence. */
  log?: EngineLog | null;
}

/** The engine answered with an error status. `message` is "API error 404: Session not found". */
export class EngineError extends Error {
  override readonly name = 'EngineError';
  readonly status: number;
  /** The engine's explanation, fit to show. */
  readonly detail: string;
  /** An engine that asks first needs these for it. Once they are there (`streamDownload`), the same request works. */
  readonly downloads: readonly EngineDownload[];

  constructor(status: number, detail: string, downloads: readonly EngineDownload[] = []) {
    super(`API error ${status}: ${detail}`);
    this.status = status;
    this.detail = detail;
    this.downloads = downloads;
  }
}

export type Method = 'GET' | 'POST' | 'PUT' | 'PATCH' | 'DELETE';

export interface RequestOptions {
  /** FormData is sent as a form, anything else as JSON. */
  body?: object | null;
  /** Doesn't log the request (for what is asked often). */
  silent?: boolean;
  signal?: AbortSignal | null;
}

export type Request = <T>(method: Method, path: string, options?: RequestOptions) => Promise<T>;

/** The request helper all calls use: JSON in, JSON out, an `EngineError` for an error status. */
export function createRequest(baseUrl: string, log: EngineLog | null): Request {
  return async <T>(method: Method, path: string, { body, silent = false, signal }: RequestOptions = {}) => {
    const url = `${baseUrl}${path}`;
    const options: RequestInit = { method };
    if (signal) options.signal = signal;
    if (body instanceof FormData) {
      options.body = body;
    } else if (body) {
      options.headers = { 'Content-Type': 'application/json' };
      options.body = JSON.stringify(body);
    }

    if (!silent) log?.log(`[API] ${method} ${url}`);
    const response = await fetch(url, options);

    if (!response.ok) {
      const { detail, downloads } = await explain(response);
      if (!silent) log?.error(`[API] ❌ ${method} ${url} → ${response.status}: ${detail}`);
      throw new EngineError(response.status, detail, downloads);
    }

    const data = await response.json() as T;
    if (!silent) log?.log(`[API] ✅ ${method} ${url}`);
    return data;
  };
}

/** The engine's `detail` (its own errors also have a `message`), else the status text; and what it has to download first. */
async function explain(response: Response): Promise<{ detail: string; downloads?: EngineDownload[] }> {
  try {
    const { detail, message, downloads } = await response.json() as { detail?: string | InvalidField[]; message?: string; downloads?: EngineDownload[] };
    return {
      detail: (Array.isArray(detail) ? detail.map(invalidField).join('; ') : detail) || message || response.statusText,
      ...(downloads && { downloads }),
    };
  } catch {
    return { detail: response.statusText };
  }
}

/** What FastAPI says about a request that doesn't fit an endpoint (status 422), one per field. */
interface InvalidField {
  /** Where: ["body", "artist"]. */
  loc: (string | number)[];
  msg: string;
}

/** "artist: Field required" */
function invalidField({ loc, msg }: InvalidField): string {
  const [where, ...field] = loc;
  return `${field.join('.') || where}: ${msg}`;
}

/** A form of the given fields; those that are undefined are left out. */
export function form(fields: Record<string, string | File | undefined>): FormData {
  const data = new FormData();
  for (const [name, value] of Object.entries(fields)) if (value !== undefined) data.append(name, value);
  return data;
}

/** An error like the one an aborted `fetch` throws. */
export function abortError(): DOMException {
  return new DOMException('Aborted', 'AbortError');
}

/** Waits; an abort ends the wait at once. */
export function wait(ms: number, signal?: AbortSignal | null): Promise<void> {
  return new Promise((resolve) => {
    const done = () => {
      clearTimeout(timer);
      signal?.removeEventListener('abort', done);
      resolve();
    };
    const timer = setTimeout(done, ms);
    signal?.addEventListener('abort', done);
  });
}
