import {
  connectedProviders,
  describeError,
  fetchApiCosts,
  fetchSubscriptionUsage,
  type ApiCosts,
  type LimitUsage,
  type Provider,
  type Settings,
  type SubscriptionUsage,
} from "./backend";
import { byId, createElement, showStatus } from "./dom";
import {
  formatCost,
  formatDateTime,
  formatPercent,
  formatRemaining,
  formatTokens,
  limitLabel,
} from "./format";
import { notifyOnce } from "./notifications";
import { providers, type ProviderInfo } from "./providers";
import { costWarning, limitWarning, type Warning } from "./warnings";

const SUBSCRIPTION_INTERVAL_MS = 5 * 60_000;
const API_INTERVAL_MS = 30 * 60_000;
const COUNTDOWN_INTERVAL_MS = 30_000;

interface ApiResult {
  costs: ApiCosts | null;
  fetchedAt: Date | null;
  error: string | null;
}

let settings: Settings;
let subscription: SubscriptionUsage | null = null;
const apiResults = new Map<Provider, ApiResult>();
let timers: number[] = [];

export function startDashboard(currentSettings: Settings) {
  settings = currentSettings;
  subscription = null;
  apiResults.clear();
  render();
  void refreshAll();
  timers = [
    window.setInterval(refreshSubscription, SUBSCRIPTION_INTERVAL_MS),
    window.setInterval(refreshCosts, API_INTERVAL_MS),
    window.setInterval(render, COUNTDOWN_INTERVAL_MS),
  ];
}

export function stopDashboard() {
  timers.forEach(clearInterval);
  timers = [];
}

export async function refreshAll() {
  const button = byId<HTMLButtonElement>("refresh");
  button.disabled = true;
  await Promise.all([refreshSubscription(), refreshCosts()]);
  button.disabled = false;
}

async function refreshSubscription() {
  const status = byId("subscription-status");
  if (!subscription) showStatus(status, "Wird geladen …");
  try {
    subscription = await fetchSubscriptionUsage(settings.claudePath);
    showStatus(status, `Stand: ${formatDateTime(new Date())}`);
  } catch (error) {
    showStatus(status, describeError(error), true);
  }
  update();
}

async function refreshCosts() {
  const status = byId("api-status");
  if (apiResults.size === 0) showStatus(status, "Wird geladen …");
  try {
    const connected = await connectedProviders();
    for (const provider of apiResults.keys()) {
      if (!connected.includes(provider)) apiResults.delete(provider);
    }
    await Promise.all(connected.map(refreshProvider));
    showStatus(
      status,
      connected.length > 0
        ? ""
        : "Nicht eingerichtet. Anbieter verbindest du in den Einstellungen.",
    );
  } catch (error) {
    showStatus(status, describeError(error), true);
  }
  update();
}

async function refreshProvider(provider: Provider) {
  try {
    const costs = await fetchApiCosts(provider);
    apiResults.set(provider, { costs, fetchedAt: new Date(), error: null });
  } catch (error) {
    const previous = apiResults.get(provider) ?? { costs: null, fetchedAt: null };
    apiResults.set(provider, { ...previous, error: describeError(error) });
  }
  update();
}

function update() {
  render();
  notifyOnce(currentWarnings()).catch((error) => console.error("Notification failed", error));
}

function currentWarnings(): Warning[] {
  const limits = subscription?.limits ?? [];
  return [
    ...limits.map((limit) => limitWarning(limit, settings.thresholds)),
    ...[...apiResults].map(
      ([provider, { costs }]) => costs && costWarning(provider, costs, settings.thresholds),
    ),
  ].filter((warning) => warning !== null);
}

function render() {
  byId("warnings").replaceChildren(
    ...currentWarnings().map(({ message }) => createElement("li", { textContent: message })),
  );
  byId("limits").replaceChildren(...(subscription?.limits ?? []).map(renderLimit));
  byId("api-costs").replaceChildren(...providers.flatMap(renderProvider));
}

function renderLimit(limit: LimitUsage): HTMLElement {
  const label = limitLabel(limit);
  const progress = createElement("progress", { max: 100, value: limit.percent });
  progress.setAttribute("aria-label", label);
  progress.classList.toggle("exceeded", limitWarning(limit, settings.thresholds) !== null);

  const details: Node[] = [];
  if (limit.resetsAt) {
    const remaining = formatRemaining(limit.resetsAt, new Date());
    details.push(
      createElement("p", {
        textContent: `Zurückgesetzt in ${remaining} (${formatDateTime(limit.resetsAt)})`,
      }),
    );
  }
  if (limit.localTokens) {
    const { input, output, cacheWrite, cacheRead } = limit.localTokens;
    details.push(
      createElement("p", {
        className: "hint",
        textContent:
          `Claude Code auf diesem Computer: ${formatTokens(input + cacheWrite)} Eingabe, ` +
          `${formatTokens(output)} Ausgabe, ${formatTokens(cacheRead)} aus dem Cache`,
      }),
    );
  }
  return createElement("article", {}, [
    createElement("div", { className: "row" }, [
      createElement("span", { textContent: label }),
      createElement("strong", { textContent: formatPercent(limit.percent) }),
    ]),
    progress,
    ...details,
  ]);
}

function renderProvider({ id, name }: ProviderInfo): HTMLElement[] {
  const result = apiResults.get(id);
  if (!result) return [];
  const status = createElement("p", { className: "status" });
  showStatus(status, result.error ?? describeAge(result), result.error !== null);
  return [
    createElement("article", { id: `${id}-costs` }, [
      createElement("h3", { textContent: name }),
      status,
      ...(result.costs ? renderCosts(result.costs) : []),
    ]),
  ];
}

function describeAge({ costs, fetchedAt }: ApiResult): string {
  if (costs?.refreshedAt) return `Daten bis: ${formatDateTime(costs.refreshedAt)}`;
  return fetchedAt ? `Abgerufen: ${formatDateTime(fetchedAt)}` : "";
}

function renderCosts({ totalCost, totalTokens, currency, models }: ApiCosts): HTMLElement[] {
  return [
    renderCostRow("Laufender Monat (UTC)", totalTokens, formatCost(totalCost, currency), "row total"),
    ...models.map(({ model, tokens, cost }) =>
      renderCostRow(model ?? "Ohne Modell", tokens, formatCost(cost, currency), "row"),
    ),
  ];
}

function renderCostRow(label: string, tokens: number | null, cost: string, className: string) {
  return createElement("div", { className }, [
    createElement("span", { textContent: label }),
    createElement("span", {
      className: "hint",
      textContent: tokens === null ? "" : `${formatTokens(tokens)} Tokens`,
    }),
    createElement("strong", { textContent: cost }),
  ]);
}
