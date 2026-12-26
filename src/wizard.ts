import { openUrl } from "@tauri-apps/plugin-opener";
import {
  deleteAdminKey,
  describeError,
  fetchSubscriptionUsage,
  hasAdminKey,
  saveAdminKey,
  saveSettings,
  type Settings,
} from "./backend";
import { byId, showStatus } from "./dom";

const CLAUDE_STEP = 1;

const steps = [...document.querySelectorAll<HTMLElement>("[data-step]")];
const claudePath = byId<HTMLInputElement>("claude-path");
const adminKey = byId<HTMLInputElement>("admin-key");
const saveKeyButton = byId<HTMLButtonElement>("save-admin-key");
const sessionThreshold = byId<HTMLInputElement>("session-threshold");
const weeklyThreshold = byId<HTMLInputElement>("weekly-threshold");
const costThreshold = byId<HTMLInputElement>("cost-threshold");

let currentStep = 0;

export function initializeWizard(onFinished: (settings: Settings) => void) {
  byId("previous-step").addEventListener("click", () => showStep(currentStep - 1));
  byId("wizard-form").addEventListener("submit", (event) => {
    event.preventDefault();
    if (currentStep < steps.length - 1) showStep(currentStep + 1);
    else void finish(onFinished);
  });
  byId("check-claude").addEventListener("click", checkClaude);
  saveKeyButton.addEventListener("click", storeAdminKey);
  byId("delete-admin-key").addEventListener("click", removeAdminKey);
  for (const link of document.querySelectorAll<HTMLElement>("[data-url]")) {
    link.addEventListener("click", () => void openUrl(link.dataset.url!));
  }
}

export function openWizard(settings: Settings) {
  claudePath.value = settings.claudePath ?? "";
  sessionThreshold.value = settings.thresholds.sessionPercent?.toString() ?? "";
  weeklyThreshold.value = settings.thresholds.weeklyPercent?.toString() ?? "";
  costThreshold.value = settings.thresholds.monthlyCostUsd?.toString() ?? "";
  adminKey.value = "";
  byId("wizard-error").textContent = "";
  void showAdminKeyStatus();
  showStep(0);
}

function showStep(index: number) {
  currentStep = index;
  steps.forEach((step, position) => {
    step.hidden = position !== index;
  });
  byId("step-counter").textContent = `Schritt ${index + 1} von ${steps.length}`;
  byId<HTMLButtonElement>("previous-step").disabled = index === 0;
  byId("next-step").textContent = index === steps.length - 1 ? "Fertig" : "Weiter";
  if (index === CLAUDE_STEP) void checkClaude();
}

async function checkClaude() {
  const status = byId("claude-status");
  showStatus(status, "Claude Code wird geprüft …");
  try {
    const usage = await fetchSubscriptionUsage(claudePath.value.trim() || null);
    showStatus(status, `✓ Verbunden über ${usage.claudePath}`);
  } catch (error) {
    showStatus(status, describeError(error), true);
  }
}

async function storeAdminKey() {
  const status = byId("admin-key-status");
  if (!adminKey.value.trim()) {
    showStatus(status, "Bitte füge zuerst einen Key ein.", true);
    return;
  }
  saveKeyButton.disabled = true;
  showStatus(status, "Key wird geprüft …");
  try {
    await saveAdminKey(adminKey.value);
    adminKey.value = "";
    await showAdminKeyStatus();
  } catch (error) {
    showStatus(status, describeError(error), true);
  }
  saveKeyButton.disabled = false;
}

async function removeAdminKey() {
  try {
    await deleteAdminKey();
    await showAdminKeyStatus();
  } catch (error) {
    showStatus(byId("admin-key-status"), describeError(error), true);
  }
}

async function showAdminKeyStatus() {
  const status = byId("admin-key-status");
  try {
    const stored = await hasAdminKey();
    byId("delete-admin-key").hidden = !stored;
    showStatus(status, stored ? "✓ Ein Admin-Key ist hinterlegt." : "Kein Admin-Key hinterlegt.");
  } catch (error) {
    showStatus(status, describeError(error), true);
  }
}

async function finish(onFinished: (settings: Settings) => void) {
  const settings: Settings = {
    setupCompleted: true,
    claudePath: claudePath.value.trim() || null,
    thresholds: {
      sessionPercent: readNumber(sessionThreshold),
      weeklyPercent: readNumber(weeklyThreshold),
      monthlyCostUsd: readNumber(costThreshold),
    },
  };
  try {
    await saveSettings(settings);
    onFinished(settings);
  } catch (error) {
    byId("wizard-error").textContent = describeError(error);
  }
}

function readNumber(input: HTMLInputElement): number | null {
  return input.value === "" ? null : input.valueAsNumber;
}
