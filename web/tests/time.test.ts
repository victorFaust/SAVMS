import { describe, expect, it } from "vitest";
import { formatDuration, formatInZone } from "@/lib/time";

describe("formatInZone", () => {
  it("shows site wall time, not browser time", () => {
    const iso = "2026-03-01T08:00:00Z";
    expect(formatInZone(iso, "Africa/Lagos", "en-GB", { timeStyle: "short" })).toBe("09:00");
    expect(formatInZone(iso, "UTC", "en-GB", { timeStyle: "short" })).toBe("08:00");
  });

  it("handles daylight saving transitions", () => {
    // Europe/Lisbon moves from UTC+0 to UTC+1 at 01:00 UTC on 29 March 2026.
    expect(formatInZone("2026-03-29T00:30:00Z", "Europe/Lisbon", "en-GB", { timeStyle: "short" })).toBe("00:30");
    expect(formatInZone("2026-03-29T01:30:00Z", "Europe/Lisbon", "en-GB", { timeStyle: "short" })).toBe("02:30");
  });
});

describe("formatDuration", () => {
  it("formats minutes as h:mm", () => {
    expect(formatDuration(485)).toBe("8:05");
    expect(formatDuration(-5)).toBe("0:00");
  });
});
