import type { ApiCosts, LimitUsage, Provider, Thresholds } from "./backend";
import { formatCost, formatPercent, limitLabel } from "./format";
import { providerName } from "./providers";

export interface Warning {
  /** Stays the same until the limit resets or the threshold changes. */
  id: string;
  message: string;
}

const RESET_ROUNDING_MS = 10 * 60_000;

function thresholdFor(limit: LimitUsage, thresholds: Thresholds): number | null {
  if (limit.group === "session") return thresholds.sessionPercent;
  if (limit.group === "weekly") return thresholds.weeklyPercent;
  return null;
}

export function limitWarning(limit: LimitUsage, thresholds: Thresholds): Warning | null {
  const threshold = thresholdFor(limit, thresholds);
  if (threshold === null || limit.percent < threshold) return null;
  // The server's reset time can vary slightly between requests.
  const period = limit.resetsAt && Math.round(Date.parse(limit.resetsAt) / RESET_ROUNDING_MS);
  const label = limitLabel(limit);
  return {
    id: [limit.kind, limit.scope, period, threshold].join("|"),
    message: `${label}: ${formatPercent(limit.percent)} verbraucht (Schwelle ${formatPercent(threshold)})`,
  };
}

export function costWarning(
  provider: Provider,
  costs: ApiCosts,
  thresholds: Thresholds,
): Warning | null {
  const threshold = thresholds.monthlyCosts[provider];
  if (threshold === undefined || costs.totalCost < threshold) return null;
  const spent = formatCost(costs.totalCost, costs.currency);
  return {
    id: ["api-costs", provider, costs.monthStart, threshold].join("|"),
    message: `API-Kosten, ${providerName(provider)}: ${spent} in diesem Monat (Schwelle ${formatCost(threshold, costs.currency)})`,
  };
}
