import type { LimitUsage } from "./backend";

const compactNumber = new Intl.NumberFormat("de", { notation: "compact", maximumFractionDigits: 1 });
const percentNumber = new Intl.NumberFormat("de", { maximumFractionDigits: 1 });
const usdNumber = new Intl.NumberFormat("de", { style: "currency", currency: "USD" });
const dateTime = new Intl.DateTimeFormat("de", {
  weekday: "short",
  day: "numeric",
  month: "short",
  hour: "2-digit",
  minute: "2-digit",
});

export const formatTokens = (tokens: number) => compactNumber.format(tokens);
export const formatPercent = (percent: number) => `${percentNumber.format(percent)} %`;
export const formatUsd = (amount: number) => usdNumber.format(amount);
export const formatDateTime = (timestamp: string | Date) => dateTime.format(new Date(timestamp));

export function formatRemaining(until: string, now: Date): string {
  const minutes = Math.max(0, Math.ceil((Date.parse(until) - now.getTime()) / 60_000));
  const days = Math.floor(minutes / 1440);
  const hours = Math.floor((minutes % 1440) / 60);
  if (days > 0) return `${days} T ${hours} Std.`;
  if (hours > 0) return `${hours} Std. ${minutes % 60} Min.`;
  return `${minutes} Min.`;
}

export function limitLabel(limit: LimitUsage): string {
  if (limit.kind === "session") return "Sitzung (5 Stunden)";
  if (limit.kind === "weekly_all") return "Woche (alle Modelle)";
  const name = limit.scope ?? limit.kind;
  return limit.group === "weekly" ? `Woche (${name})` : name;
}
