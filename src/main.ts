import { describeError, loadSettings, type Settings } from "./backend";
import { refreshAll, startDashboard, stopDashboard } from "./dashboard";
import { byId } from "./dom";
import { initializeWizard, openWizard } from "./wizard";

let settings: Settings;

function showDashboard(updatedSettings: Settings) {
  settings = updatedSettings;
  byId("wizard").hidden = true;
  byId("dashboard").hidden = false;
  startDashboard(settings);
}

function showWizard() {
  stopDashboard();
  byId("dashboard").hidden = true;
  byId("wizard").hidden = false;
  openWizard(settings);
}

byId("refresh").addEventListener("click", refreshAll);
byId("open-setup").addEventListener("click", showWizard);
initializeWizard(showDashboard);

try {
  settings = await loadSettings();
  if (settings.setupCompleted) showDashboard(settings);
  else showWizard();
} catch (error) {
  document.body.textContent = describeError(error);
}
