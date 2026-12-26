import { describe, expect, it } from "vitest";
import type { LimitUsage } from "./backend";
import { formatRemaining, limitLabel } from "./format";

describe("formatRemaining", () => {
  it("uses the two largest units", () => {
    const now = new Date("2026-12-25T10:00:00Z");
    expect(formatRemaining("2026-12-28T12:30:00Z", now)).toBe("3 T 2 Std.");
    expect(formatRemaining("2026-12-25T13:20:00Z", now)).toBe("3 Std. 20 Min.");
    expect(formatRemaining("2026-12-25T09:00:00Z", now)).toBe("0 Min.");
  });
});

describe("limitLabel", () => {
  const limit = (kind: string, group: string, scope: string | null = null): LimitUsage => ({
    kind,
    group,
    scope,
    percent: 0,
    resetsAt: null,
    localTokens: null,
  });

  it("names known limits and falls back to the server's name for new ones", () => {
    expect(limitLabel(limit("session", "session"))).toBe("Sitzung (5 Stunden)");
    expect(limitLabel(limit("weekly_all", "weekly"))).toBe("Woche (alle Modelle)");
    expect(limitLabel(limit("weekly_scoped", "weekly", "Opus"))).toBe("Woche (Opus)");
    expect(limitLabel(limit("daily_new", "daily"))).toBe("daily_new");
  });
});
