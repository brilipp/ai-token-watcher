// @vitest-environment jsdom
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import indexHtml from "../index.html?raw";
import type { ApiCosts, Provider, Settings, SubscriptionUsage } from "./backend";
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
  currency: "USD",
  totalCost: 12,
  totalTokens: 5000,
  models: [{ model: "claude-opus-5-6", cost: 12, tokens: 5000 }],
};
const configured: Settings = {
  setupCompleted: true,
  claudePath: null,
  thresholds: { sessionPercent: 80, weeklyPercent: 80, monthlyCosts: { anthropic: 10 } },
};

let settings: Settings;
let stored: Map<Provider, string>;
let failingProvider: Provider | null;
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
  stored = new Map();
  failingProvider = null;
  respondToUsage = () => usage;
  notifications.length = 0;
  localStorage.clear();
  vi.stubGlobal("Notification", FakeNotification);
  mockIPC((command, payload) => {
    const input = payload as {
      settings: Settings;
      provider: Provider;
      credential: string;
    };
    switch (command) {
      case "load_settings":
        return settings;
      case "save_settings":
        settings = input.settings;
        return;
      case "fetch_subscription_usage":
        return respondToUsage();
      case "connected_providers":
        return [...stored.keys()];
      case "connect_provider":
        if (!input.credential.startsWith("valid")) throw { kind: "keyRejected" };
        stored.set(input.provider, input.credential);
        return;
      case "disconnect_provider":
        stored.delete(input.provider);
        return;
      case "fetch_api_costs":
        if (input.provider === failingProvider) throw { kind: "keyRejected" };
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
    thresholds: { sessionPercent: 55.5, weeklyPercent: null, monthlyCosts: { anthropic: 10 } },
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

it("connects each provider separately and never keeps a key on the page", async () => {
  settings.setupCompleted = false;
  await startApp();
  goToStep(3);
  expect(byId("providers").children).toHaveLength(5);

  setValue("openAi-credential", "wrong-key");
  byId("openAi-connect").click();
  await vi.waitFor(() => expect(text("openAi-status")).toContain("abgelehnt"));
  expect(stored.size).toBe(0);

  for (const provider of ["openAi", "mistral"]) {
    setValue(`${provider}-credential`, "valid-key");
    byId(`${provider}-connect`).click();
    await vi.waitFor(() => expect(text(`${provider}-status`)).toContain("✓"));
    expect(byId<HTMLInputElement>(`${provider}-credential`).value).toBe("");
  }
  expect([...stored.keys()]).toEqual(["openAi", "mistral"]);

  byId("mistral-disconnect").click();
  await vi.waitFor(() => expect(text("mistral-status")).toContain("entfernt"));
  expect([...stored.keys()]).toEqual(["openAi"]);

  setValue("xai-credential", "typed-but-not-saved");
  byId("next-step").click();
  expect(byId<HTMLInputElement>("openAi-cost-threshold").disabled).toBe(false);
  expect(byId<HTMLInputElement>("mistral-cost-threshold").disabled).toBe(true);
  setValue("openAi-cost-threshold", "20");
  byId("next-step").click();

  await vi.waitFor(() => expect(byId("dashboard").hidden).toBe(false));
  expect(settings.thresholds.monthlyCosts).toEqual({ anthropic: 10, openAi: 20 });
  expect(byId<HTMLInputElement>("xai-credential").value).toBe("");
  expect(JSON.stringify(settings) + JSON.stringify(localStorage)).not.toContain("valid-key");
});

it("hides keys while typing", async () => {
  await startApp();
  for (const provider of ["anthropic", "openAi", "mistral", "xai"]) {
    expect(byId<HTMLInputElement>(`${provider}-credential`).type).toBe("password");
  }
});

it("shows the other providers when one fails", async () => {
  stored.set("anthropic", "valid-key").set("openAi", "valid-key");
  failingProvider = "openAi";
  await startApp();

  await vi.waitFor(() => expect(text("openAi-costs")).toContain("abgelehnt"));
  await vi.waitFor(() => expect(text("anthropic-costs")).toContain("claude-opus-5-6"));
});

it("shows usage and costs and notifies once per warning", async () => {
  stored.set("anthropic", "valid-key");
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
  stored.set("anthropic", "valid-key");
  respondToUsage = () => {
    throw { kind: "claudeNotFound" };
  };
  await startApp();

  await vi.waitFor(() => expect(text("api-costs")).toContain("claude-opus-5-6"));
  expect(text("subscription-status")).toBe("Claude Code wurde nicht gefunden.");
});
