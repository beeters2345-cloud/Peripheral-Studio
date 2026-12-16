// Bridge to the Rust core. Outside Tauri (plain `vite` in a browser) there is no device access:
// the UI then shows an explicit "no backend" state instead of invented devices.
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { DeviceInfo } from "./types";

export const hasBackend = () => isTauri();

export async function listDevices(): Promise<DeviceInfo[]> {
  if (!hasBackend()) return [];
  return invoke<DeviceInfo[]>("list_devices");
}

export interface AppInfo { version: string; license: string; platform?: string; arch?: string; kind?: string; beta_platform?: boolean; data_dir?: string; extensions_dir?: string; extension_api?: number; migration_error?: string | null }

export async function appInfo(): Promise<AppInfo | null> {
  if (!hasBackend()) return null;
  return invoke("app_info");
}

export function onDevices(cb: (list: DeviceInfo[]) => void): () => void {
  if (!hasBackend()) return () => {};
  let unlisten: (() => void) | undefined;
  let cancelled = false;
  listen<DeviceInfo[]>("devices", (e) => cb(e.payload)).then((u) => {
    if (cancelled) u();
    else unlisten = u;
  });
  return () => {
    cancelled = true;
    unlisten?.();
  };
}

export const win = {
  minimize: () => hasBackend() && getCurrentWindow().minimize(),
  toggleMaximize: () => hasBackend() && getCurrentWindow().toggleMaximize(),
  close: () => hasBackend() && getCurrentWindow().close(),
};
