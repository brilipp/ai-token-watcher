import { describe, expect, it } from "vitest";
import type { ApiCosts, LimitUsage } from "./backend";
import { costWarning, limitWarning } from "./warnings";

const thresholds = { sessionPercent: 80, weeklyPercent: null, monthlyCosts: { openAi: 50 } };
const session: LimitUsage = {
  kind: "session",
  group: "session",
  scope: null,
  percent: 80,
  resetsAt: "2026-12-25T13:20:00Z",
  localTokens: null,
};
const costs: ApiCosts = {
  monthStart: "2026-12-01T00:00:00Z",
  refreshedAt: null,
  currency: "EUR",
  totalCost: 49.99,
  totalTokens: 0,
  models: [],
};

describe("limitWarning", () => {
  it("warns once the threshold is reached", () => {
    expect(limitWarning({ ...session, percent: 79.9 }, thresholds)).toBeNull();
    expect(limitWarning(session, thresholds)?.message).toContain("80");
  });

  it("stays silent when the threshold is switched off", () => {
    expect(limitWarning({ ...session, group: "weekly", percent: 100 }, thresholds)).toBeNull();
  });

  it("keeps its id within a window and changes it after a reset", () => {
    const id = limitWarning(session, thresholds)?.id;
    const sameWindow = { ...session, percent: 95, resetsAt: "2026-12-25T13:19:59.6Z" };
    const nextWindow = { ...session, resetsAt: "2026-12-25T18:20:00Z" };
    expect(limitWarning(sameWindow, thresholds)?.id).toBe(id);
    expect(limitWarning(nextWindow, thresholds)?.id).not.toBe(id);
  });
});

describe("costWarning", () => {
  it("warns once the monthly amount is reached", () => {
    expect(costWarning("openAi", costs, thresholds)).toBeNull();
    expect(costWarning("openAi", { ...costs, totalCost: 50 }, thresholds)?.message).toContain("€");
  });

  it("applies each threshold only to its provider", () => {
    expect(costWarning("xai", { ...costs, totalCost: 999 }, thresholds)).toBeNull();
  });
});
