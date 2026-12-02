// Thin fetch wrapper around the SAVMS API.
// - Same-origin requests to /api/v1 (Next.js rewrites them to the Rust API), so the
//   HTTP-only session cookie is sent automatically and never touched by JavaScript.
// - Problem+json errors become a typed ApiError carrying the server's code and correlation ID.
// - Mutations that must not be duplicated pass an idempotency key (see useIdempotencyKey).

import type { components } from "./schema";

export type Schemas = components["schemas"];

export class ApiError extends Error {
  constructor(
    public readonly status: number,
    public readonly code: string,
    public readonly detail: string | null,
    public readonly correlationId: string | null,
  ) {
    super(detail ?? code);
    this.name = "ApiError";
  }

  static async fromResponse(res: Response): Promise<ApiError> {
    let body: Partial<Schemas["Problem"]> = {};
    try {
      body = await res.json();
    } catch {
      // Not problem+json (e.g. proxy error page); fall back to status only.
    }
    return new ApiError(
      res.status,
      body.code ?? (res.status >= 500 ? "internal" : "unknown"),
      body.detail ?? null,
      body.correlation_id ?? res.headers.get("x-correlation-id"),
    );
  }
}

export class NetworkError extends Error {
  constructor() {
    super("network_error");
    this.name = "NetworkError";
  }
}

type Method = "GET" | "POST" | "PATCH" | "PUT" | "DELETE";

export interface RequestOptions {
  method?: Method;
  body?: unknown;
  idempotencyKey?: string;
  signal?: AbortSignal;
}

export async function api<T>(path: string, opts: RequestOptions = {}): Promise<T> {
  const headers: Record<string, string> = { Accept: "application/json" };
  if (opts.body !== undefined) headers["Content-Type"] = "application/json";
  if (opts.idempotencyKey) headers["Idempotency-Key"] = opts.idempotencyKey;

  let res: Response;
  try {
    res = await fetch(`/api/v1${path}`, {
      method: opts.method ?? "GET",
      headers,
      body: opts.body === undefined ? undefined : JSON.stringify(opts.body),
      credentials: "same-origin",
      cache: "no-store",
      signal: opts.signal,
    });
  } catch (e) {
    if (e instanceof DOMException && e.name === "AbortError") throw e;
    throw new NetworkError();
  }

  if (!res.ok) throw await ApiError.fromResponse(res);
  if (res.status === 204) return undefined as T;
  const text = await res.text();
  return (text ? JSON.parse(text) : undefined) as T;
}

/** Client errors (4xx) are deterministic: retrying them only repeats the failure. */
export function shouldRetry(failureCount: number, error: unknown): boolean {
  if (error instanceof ApiError && error.status < 500) return false;
  return failureCount < 2;
}
