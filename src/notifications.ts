import {
  isPermissionGranted,
  requestPermission,
  sendNotification,
} from "@tauri-apps/plugin-notification";
import type { Warning } from "./warnings";

const STORAGE_KEY = "notified-warnings";

export async function notifyOnce(warnings: Warning[]) {
  const notified: string[] = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "[]");
  const unseen = warnings.filter((warning) => !notified.includes(warning.id));
  if (unseen.length === 0) return;
  if (!(await isPermissionGranted()) && (await requestPermission()) !== "granted") return;

  for (const warning of unseen) {
    sendNotification({ title: "AI Token Watcher", body: warning.message });
  }
  const recent = [...notified, ...unseen.map((warning) => warning.id)].slice(-50);
  localStorage.setItem(STORAGE_KEY, JSON.stringify(recent));
}
