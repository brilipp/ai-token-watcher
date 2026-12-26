import {
  describeError,
  fetchApiCosts,
  fetchSubscriptionUsage,
  hasAdminKey,
  type ApiCosts,
  type LimitUsage,
  type Settings,
  type SubscriptionUsage,
} from "./backend";
import { byId, createElement, showStatus } from "./dom";
import {
  formatDateTime,
  formatPercent,
  formatRemaining,
  formatTokens,
  formatUsd,
  limitLabel,
} from "./format";
import { notifyOnce } from "./notifications";
import { costWarning, limitWarning, type Warning } from "./warnings";

const SUBSCRIPTION_INTERVAL_MS = 5 * 60_000;
const API_INTERVAL_MS = 30 * 60_000;
const COUNTDOWN_INTERVAL_MS = 30_000;

let settings: Settings;
let subscription: SubscriptionUsage | null = null;
let costs: ApiCosts | null = null;
let timers: number[] = [];

export function startDashboard(currentSettings: Settings) {
  settings = currentSettings;
  subscription = null;
  costs = null;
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
  if (!costs) showStatus(status, "Wird geladen …");
  try {
    if (!(await hasAdminKey())) {
      costs = null;
      showStatus(status, "Nicht eingerichtet. Einen Admin-Key hinterlegst du in den Einstellungen.");
    } else {
      costs = await fetchApiCosts();
      showStatus(
        status,
        costs.refreshedAt
          ? `Daten bis: ${formatDateTime(costs.refreshedAt)}`
          : "Für diesen Monat liegen noch keine Daten vor.",
      );
    }
  } catch (error) {
    showStatus(status, describeError(error), true);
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
    costs && costWarning(costs, settings.thresholds),
  ].filter((warning) => warning !== null);
}

function render() {
  byId("warnings").replaceChildren(
    ...currentWarnings().map(({ message }) => createElement("li", { textContent: message })),
  );
  byId("limits").replaceChildren(...(subscription?.limits ?? []).map(renderLimit));
  byId("api-costs").replaceChildren(...(costs ? renderCosts(costs) : []));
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

function renderCosts({ totalUsd, totalTokens, models }: ApiCosts): HTMLElement[] {
  return [
    renderCostRow("Laufender Monat (UTC)", totalTokens, totalUsd, "row total"),
    ...models.map(({ model, tokens, costUsd }) =>
      renderCostRow(model ?? "Ohne Modell", tokens, costUsd, "row"),
    ),
  ];
}

function renderCostRow(label: string, tokens: number, costUsd: number, className: string) {
  return createElement("div", { className }, [
    createElement("span", { textContent: label }),
    createElement("span", { className: "hint", textContent: `${formatTokens(tokens)} Tokens` }),
    createElement("strong", { textContent: formatUsd(costUsd) }),
  ]);
}
