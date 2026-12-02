import { afterEach, describe, expect, it, vi } from "vitest";
import { api, ApiError, NetworkError, shouldRetry } from "@/lib/api/client";

afterEach(() => vi.unstubAllGlobals());

describe("api()", () => {
  it("turns problem+json into ApiError with code and correlation id", async () => {
    const body = { type: "x", title: "Conflict", status: 409, code: "email_taken", detail: "taken", correlation_id: "abc-123" };
    vi.stubGlobal("fetch", vi.fn().mockResolvedValue(new Response(JSON.stringify(body), { status: 409 })));
    const err = await api("/tenants", { method: "POST", body: {} }).catch((e) => e);
    expect(err).toBeInstanceOf(ApiError);
    expect(err).toMatchObject({ status: 409, code: "email_taken", correlationId: "abc-123" });
  });

  it("sends the idempotency key and JSON body", async () => {
    const fetchMock = vi.fn().mockResolvedValue(new Response(null, { status: 204 }));
    vi.stubGlobal("fetch", fetchMock);
    await api("/x", { method: "POST", body: { a: 1 }, idempotencyKey: "key-1" });
    const [url, init] = fetchMock.mock.calls[0];
    expect(url).toBe("/api/v1/x");
    expect(init.headers["Idempotency-Key"]).toBe("key-1");
    expect(init.body).toBe('{"a":1}');
  });

  it("reports network failures distinctly", async () => {
    vi.stubGlobal("fetch", vi.fn().mockRejectedValue(new TypeError("Failed to fetch")));
    await expect(api("/me")).rejects.toBeInstanceOf(NetworkError);
  });

  it("never retries client errors", () => {
    expect(shouldRetry(0, new ApiError(422, "x", null, null))).toBe(false);
    expect(shouldRetry(0, new ApiError(503, "x", null, null))).toBe(true);
    expect(shouldRetry(2, new NetworkError())).toBe(false);
  });
});
