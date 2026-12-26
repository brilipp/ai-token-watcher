import { openUrl } from "@tauri-apps/plugin-opener";
import {
  connectedProviders,
  connectProvider,
  describeError,
  disconnectProvider,
  type Provider,
  type Thresholds,
} from "./backend";
import { byId, createElement, showStatus } from "./dom";
import { providers, type ProviderInfo } from "./providers";

const connections = new Map(providers.map((provider) => [provider.id, createConnection(provider)]));
const thresholdFields = new Map(
  providers.map((provider) => [provider.id, createThresholdField(provider)]),
);

export function initializeProviderSetup() {
  byId("providers").replaceChildren(...[...connections.values()].map(({ element }) => element));
  byId("cost-thresholds").replaceChildren(
    ...[...thresholdFields.values()].map(({ element }) => element),
  );
}

export function openProviderSetup({ monthlyCosts }: Thresholds) {
  clearCredentials();
  for (const [id, { input }] of thresholdFields) input.value = monthlyCosts[id]?.toString() ?? "";
  void showConnections();
}

export function clearCredentials() {
  for (const { input } of connections.values()) input.value = "";
}

export function readMonthlyCosts(): Thresholds["monthlyCosts"] {
  return Object.fromEntries(
    [...thresholdFields]
      .filter(([, { input }]) => input.value !== "")
      .map(([id, { input }]) => [id, input.valueAsNumber]),
  );
}

async function showConnections() {
  const status = byId("providers-status");
  try {
    const connected = await connectedProviders();
    showStatus(status, "");
    for (const { id } of providers) showConnected(id, connected.includes(id));
  } catch (error) {
    showStatus(status, describeError(error), true);
  }
}

function showConnected(id: Provider, isConnected: boolean) {
  const { state, disconnectButton } = connections.get(id)!;
  state.textContent = isConnected ? "✓ Verbunden" : "";
  disconnectButton.hidden = !isConnected;

  const { element, input } = thresholdFields.get(id)!;
  element.hidden = !isConnected;
  // An invalid value in a hidden field would silently block the form.
  input.disabled = !isConnected;
}

function createConnection({ id, name, credentialLabel, isSecret, steps, hint }: ProviderInfo) {
  const state = createElement("span", { className: "hint" });
  const input = createElement("input", {
    id: `${id}-credential`,
    type: isSecret ? "password" : "text",
    autocomplete: "off",
    spellcheck: false,
  });
  const connectButton = createElement("button", {
    id: `${id}-connect`,
    type: "button",
    textContent: "Prüfen und speichern",
  });
  const disconnectButton = createElement("button", {
    id: `${id}-disconnect`,
    type: "button",
    textContent: "Verbindung entfernen",
    hidden: true,
  });
  const status = createElement("p", { id: `${id}-status`, className: "status" });

  connectButton.addEventListener("click", async () => {
    if (!input.value.trim()) {
      showStatus(status, "Das Feld ist noch leer.", true);
      return;
    }
    connectButton.disabled = true;
    showStatus(status, "Verbindung wird geprüft …");
    try {
      await connectProvider(id, input.value);
      input.value = "";
      showConnected(id, true);
      showStatus(status, "✓ Verbunden und gespeichert.");
    } catch (error) {
      showStatus(status, describeError(error), true);
    }
    connectButton.disabled = false;
  });
  disconnectButton.addEventListener("click", async () => {
    try {
      await disconnectProvider(id);
      showConnected(id, false);
      showStatus(status, "Verbindung entfernt.");
    } catch (error) {
      showStatus(status, describeError(error), true);
    }
  });

  const element = createElement("details", {}, [
    createElement("summary", {}, [
      createElement("strong", { textContent: name }),
      document.createTextNode(" "),
      state,
    ]),
    createElement(
      "ol",
      {},
      steps.map(({ text, link }) =>
        createElement("li", { textContent: `${text} ` }, link ? [createLink(link)] : []),
      ),
    ),
    createElement("label", { textContent: credentialLabel }, [input]),
    createElement("div", { className: "actions" }, [connectButton, disconnectButton]),
    status,
    ...(hint ? [createElement("p", { className: "hint", textContent: hint })] : []),
  ]);
  return { element, input, state, disconnectButton };
}

function createLink({ label, url }: { label: string; url: string }) {
  const link = createElement("button", { className: "link", type: "button", textContent: label });
  link.addEventListener("click", () => void openUrl(url));
  return link;
}

function createThresholdField({ id, name, costUnit }: ProviderInfo) {
  const input = createElement("input", {
    id: `${id}-cost-threshold`,
    type: "number",
    min: "0.01",
    step: "any",
    disabled: true,
  });
  const element = createElement(
    "label",
    { textContent: `API-Kosten pro Monat, ${name} (${costUnit})`, hidden: true },
    [input],
  );
  return { element, input };
}
