import type { Provider } from "./backend";

interface SetupStep {
  text: string;
  link?: { label: string; url: string };
}

export interface ProviderInfo {
  id: Provider;
  name: string;
  credentialLabel: string;
  isSecret: boolean;
  costUnit: string;
  steps: SetupStep[];
  hint?: string;
}

const accountCurrency = "Währung deines Kontos";

export const providers: ProviderInfo[] = [
  {
    id: "anthropic",
    name: "Claude (Anthropic)",
    credentialLabel: "Admin-Key",
    isSecret: true,
    costUnit: "US-Dollar",
    steps: [
      {
        text: "Richte in der Console eine Organisation ein, falls du noch keine hast.",
        link: {
          label: "Organisation öffnen",
          url: "https://platform.claude.com/settings/organization",
        },
      },
      {
        text: "Erstelle dort einen Admin-Key. Er beginnt mit sk-ant-admin, ein normaler API-Key funktioniert nicht.",
        link: {
          label: "Anleitung öffnen",
          url: "https://platform.claude.com/docs/en/manage-claude/admin-api-keys",
        },
      },
    ],
  },
  {
    id: "openAi",
    name: "OpenAI",
    credentialLabel: "Admin-Key",
    isSecret: true,
    costUnit: "US-Dollar",
    steps: [
      {
        text: "Erstelle als Inhaber der Organisation einen Admin-Key. Ein normaler API-Key funktioniert nicht.",
        link: {
          label: "Admin-Keys öffnen",
          url: "https://platform.openai.com/settings/organization/admin-keys",
        },
      },
    ],
  },
  {
    id: "gemini",
    name: "Gemini (Google)",
    credentialLabel: "Tabelle (projekt.dataset.gcp_billing_export_v1_…)",
    isSecret: false,
    costUnit: accountCurrency,
    steps: [
      {
        text: "Aktiviere in Google Cloud den Export der Abrechnungsdaten nach BigQuery (Standardnutzungskosten).",
        link: {
          label: "Anleitung öffnen",
          url: "https://docs.cloud.google.com/billing/docs/how-to/export-data-bigquery-setup",
        },
      },
      {
        text: "Installiere die Google Cloud CLI und melde dich im Terminal mit „gcloud auth login“ an.",
        link: {
          label: "Installationsanleitung",
          url: "https://docs.cloud.google.com/sdk/docs/install-sdk",
        },
      },
      { text: "Füge hier den vollständigen Namen der Export-Tabelle ein." },
    ],
    hint: "Google bietet keine Kostenabfrage per Gemini-Key an, deshalb der Umweg. Nach dem Aktivieren kann es dauern, bis die ersten Daten erscheinen. Dein Google-Login bleibt bei der Google Cloud CLI.",
  },
  {
    id: "mistral",
    name: "Mistral",
    credentialLabel: "API-Key",
    isSecret: true,
    costUnit: accountCurrency,
    steps: [
      {
        text: "Erstelle einen API-Key mit einem Konto, das die Nutzung der ganzen Organisation sehen darf.",
        link: {
          label: "Anleitung öffnen",
          url: "https://docs.mistral.ai/admin/identity-access/api-keys",
        },
      },
    ],
    hint: "Mistral meldet hier nur die Gesamtkosten. Tokens und Kosten nach Modell gibt es nur mit einem Enterprise-Vertrag.",
  },
  {
    id: "xai",
    name: "Grok (xAI)",
    credentialLabel: "Management-Key",
    isSecret: true,
    costUnit: "US-Dollar",
    steps: [
      {
        text: "Erstelle in der xAI-Console einen Management-Key für dein Team. Leserechte für Billing genügen, ein normaler API-Key funktioniert nicht.",
        link: {
          label: "Anleitung öffnen",
          url: "https://docs.x.ai/developers/management-api-guide",
        },
      },
    ],
  },
];

export function providerName(id: Provider): string {
  return providers.find((provider) => provider.id === id)?.name ?? id;
}
