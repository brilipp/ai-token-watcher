import { invoke } from "@tauri-apps/api/core";

export type Provider = "anthropic" | "openAi" | "gemini" | "mistral" | "xai";

export interface Thresholds {
  sessionPercent: number | null;
  weeklyPercent: number | null;
  /** In the currency the provider bills in. */
  monthlyCosts: Partial<Record<Provider, number>>;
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
  currency: string;
  totalCost: number;
  /** `null` if the provider only reports costs. */
  totalTokens: number | null;
  models: { model: string | null; cost: number; tokens: number }[];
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
  keyMissing: "Es ist kein Key hinterlegt.",
  keyRejected:
    "Der Anbieter hat den Key abgelehnt. Prüfe, ob es die richtige Art von Key ist und ob er die nötigen Rechte hat.",
  gcloudNotFound: "Die Google Cloud CLI (gcloud) wurde nicht gefunden.",
  gcloudFailed:
    "Die Google Cloud CLI hat keinen Zugang geliefert. Melde dich im Terminal mit „gcloud auth login“ an.",
  billingTableInvalid: "Der Tabellenname muss die Form projekt.dataset.tabelle haben.",
  billingTableInaccessible:
    "Die Tabelle wurde nicht gefunden, oder dein Google-Konto darf sie nicht abfragen.",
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
export const connectedProviders = () => invoke<Provider[]>("connected_providers");
export const connectProvider = (provider: Provider, credential: string) =>
  invoke<void>("connect_provider", { provider, credential });
export const disconnectProvider = (provider: Provider) =>
  invoke<void>("disconnect_provider", { provider });
export const fetchApiCosts = (provider: Provider) =>
  invoke<ApiCosts>("fetch_api_costs", { provider });
