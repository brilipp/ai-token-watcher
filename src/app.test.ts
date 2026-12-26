// @vitest-environment jsdom
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import indexHtml from "../index.html?raw";
import type { ApiCosts, Settings, SubscriptionUsage } from "./backend";
import { byId } from "./dom";

const usage: SubscriptionUsage = {
  claudePath: "/usr/bin/claude",
  limits: [
    {
      kind: "session",
      group: "session",
      scope: null,
      percent: 85,
      resetsAt: "2099-01-01T00:00:00Z",
      localTokens: { input: 1, output: 2, cacheWrite: 3, cacheRead: 4 },
    },
  ],
};
const costs: ApiCosts = {
  monthStart: "2026-12-01T00:00:00Z",
  refreshedAt: "2026-12-25T08:00:00Z",
  totalUsd: 12,
  totalTokens: 5000,
  models: [{ model: "claude-opus-5-6", costUsd: 12, tokens: 5000 }],
};
const configured: Settings = {
  setupCompleted: true,
  claudePath: null,
  thresholds: { sessionPercent: 80, weeklyPercent: 80, monthlyCostUsd: 10 },
};

let settings: Settings;
let storedKey: string | null;
let respondToUsage: () => SubscriptionUsage;
const notifications: string[] = [];

class FakeNotification {
  static permission = "granted";
  constructor(_title: string, { body }: { body: string }) {
    notifications.push(body);
  }
}

beforeEach(() => {
  settings = structuredClone(configured);
  storedKey = null;
  respondToUsage = () => usage;
  notifications.length = 0;
  localStorage.clear();
  vi.stubGlobal("Notification", FakeNotification);
  mockIPC((command, payload) => {
    const input = payload as { settings: Settings; key: string };
    switch (command) {
      case "load_settings":
        return settings;
      case "save_settings":
        settings = input.settings;
        return;
      case "fetch_subscription_usage":
        return respondToUsage();
      case "has_admin_key":
        return storedKey !== null;
      case "save_admin_key":
        if (!input.key.startsWith("sk-ant-admin")) throw { kind: "adminKeyRejected" };
        storedKey = input.key;
        return;
      case "delete_admin_key":
        storedKey = null;
        return;
      case "fetch_api_costs":
        return costs;
    }
    throw new Error(`Unexpected command ${command}`);
  });
});

afterEach(() => {
  byId("open-setup").click(); // Stops the dashboard's timers.
  clearMocks();
  vi.unstubAllGlobals();
});

async function startApp() {
  const page = new DOMParser().parseFromString(indexHtml, "text/html");
  document.body.innerHTML = page.body.innerHTML;
  vi.resetModules();
  await import("./main");
}

const text = (id: string) => byId(id).textContent;
const setValue = (id: string, value: string) => {
  byId<HTMLInputElement>(id).value = value;
};
const goToStep = (step: number) => {
  for (let current = 1; current < step; current++) byId("next-step").click();
};

it("guides through the setup on first start and saves the choices", async () => {
  settings.setupCompleted = false;
  await startApp();
  expect(byId("dashboard").hidden).toBe(true);
  expect(text("step-counter")).toBe("Schritt 1 von 4");

  goToStep(2);
  await vi.waitFor(() => expect(text("claude-status")).toContain("/usr/bin/claude"));

  goToStep(3);
  setValue("session-threshold", "55.5");
  setValue("weekly-threshold", "");
  byId("next-step").click();

  await vi.waitFor(() => expect(byId("dashboard").hidden).toBe(false));
  expect(settings).toEqual({
    setupCompleted: true,
    claudePath: null,
    thresholds: { sessionPercent: 55.5, weeklyPercent: null, monthlyCostUsd: 10 },
  });
});

it("rejects invalid thresholds", async () => {
  settings.setupCompleted = false;
  await startApp();
  goToStep(4);
  setValue("session-threshold", "150");
  byId("next-step").click();

  expect(settings.setupCompleted).toBe(false);
  expect(byId("wizard").hidden).toBe(false);
});

it("stores only accepted admin keys and removes them again", async () => {
  settings.setupCompleted = false;
  await startApp();
  goToStep(3);

  setValue("admin-key", "sk-ant-api-wrong");
  byId("save-admin-key").click();
  await vi.waitFor(() => expect(text("admin-key-status")).toContain("abgelehnt"));
  expect(storedKey).toBeNull();

  setValue("admin-key", "sk-ant-admin-valid");
  byId("save-admin-key").click();
  await vi.waitFor(() => expect(text("admin-key-status")).toContain("ist hinterlegt"));
  expect(byId<HTMLInputElement>("admin-key").value).toBe("");

  byId("delete-admin-key").click();
  await vi.waitFor(() => expect(text("admin-key-status")).toContain("Kein Admin-Key"));
  expect(storedKey).toBeNull();
});

it("shows usage and costs and notifies once per warning", async () => {
  storedKey = "sk-ant-admin-valid";
  await startApp();

  await vi.waitFor(() => expect(notifications).toHaveLength(2));
  expect(text("limits")).toContain("85");
  expect(text("api-costs")).toContain("claude-opus-5-6");
  expect(byId("warnings").children).toHaveLength(2);

  const refresh = byId<HTMLButtonElement>("refresh");
  await vi.waitFor(() => expect(refresh.disabled).toBe(false));
  refresh.click();
  await vi.waitFor(() => expect(refresh.disabled).toBe(false));
  expect(notifications).toHaveLength(2);
});

it("shows costs even when the subscription can't be read", async () => {
  storedKey = "sk-ant-admin-valid";
  respondToUsage = () => {
    throw { kind: "claudeNotFound" };
  };
  await startApp();

  await vi.waitFor(() => expect(text("api-costs")).toContain("claude-opus-5-6"));
  expect(text("subscription-status")).toBe("Claude Code wurde nicht gefunden.");
});
