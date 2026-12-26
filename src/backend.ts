import { invoke } from "@tauri-apps/api/core";

export interface Thresholds {
  sessionPercent: number | null;
  weeklyPercent: number | null;
  monthlyCostUsd: number | null;
}

export interface Settings {
  setupCompleted: boolean;
  claudePath: string | null;
  thresholds: Thresholds;
}

export interface TokenTotals {
  input: number;
  output: number;
  cacheWrite: number;
  cacheRead: number;
}

export interface LimitUsage {
  kind: string;
  group: string;
  scope: string | null;
  percent: number;
  resetsAt: string | null;
  localTokens: TokenTotals | null;
}

export interface SubscriptionUsage {
  claudePath: string;
  limits: LimitUsage[];
}

export interface ApiCosts {
  monthStart: string;
  refreshedAt: string | null;
  totalUsd: number;
  totalTokens: number;
  models: { model: string | null; costUsd: number; tokens: number }[];
}

interface BackendError {
  kind: keyof typeof errorMessages;
  detail?: string;
}

const errorMessages = {
  claudeNotFound: "Claude Code wurde nicht gefunden.",
  claudeFailed: "Claude Code hat einen Fehler gemeldet.",
  claudeTimedOut: "Claude Code hat nicht rechtzeitig geantwortet.",
  planLimitsUnavailable:
    "Claude Code liefert gerade keine Abo-Limits. Prüfe, ob du dort mit deinem Abo angemeldet bist, oder versuch es später noch einmal.",
  adminKeyMissing: "Es ist kein Admin-Key hinterlegt.",
  adminKeyRejected: "Anthropic hat den Key abgelehnt. Es muss ein Admin-Key sein.",
  apiFailed: "Die API-Kosten konnten nicht geladen werden.",
  keychainFailed: "Der Schlüsselbund ist nicht verfügbar.",
  settingsFailed: "Die Einstellungen konnten nicht gelesen oder gespeichert werden.",
};

export function describeError(error: unknown): string {
  if (typeof error === "object" && error !== null && "kind" in error) {
    const { kind, detail } = error as BackendError;
    return detail ? `${errorMessages[kind]} (${detail})` : errorMessages[kind];
  }
  return String(error);
}

export const loadSettings = () => invoke<Settings>("load_settings");
export const saveSettings = (settings: Settings) => invoke<void>("save_settings", { settings });
export const fetchSubscriptionUsage = (claudePath: string | null) =>
  invoke<SubscriptionUsage>("fetch_subscription_usage", { claudePath });
export const hasAdminKey = () => invoke<boolean>("has_admin_key");
export const saveAdminKey = (key: string) => invoke<void>("save_admin_key", { key });
export const deleteAdminKey = () => invoke<void>("delete_admin_key");
export const fetchApiCosts = () => invoke<ApiCosts>("fetch_api_costs");
