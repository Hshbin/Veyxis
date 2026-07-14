import { invoke } from "@tauri-apps/api/core";

export type BootstrapState = {
  appName: string;
  version: string;
  dataDir: string;
  databaseReady: boolean;
  keychainAvailable: boolean;
  networkMode: "direct";
};

const browserFallback: BootstrapState = {
  appName: "Veyxis",
  version: "0.1.0-dev",
  dataDir: "Tauri runtime required",
  databaseReady: false,
  keychainAvailable: false,
  networkMode: "direct",
};

export async function getBootstrapState(): Promise<BootstrapState> {
  if (!("__TAURI_INTERNALS__" in window)) {
    return browserFallback;
  }

  return invoke<BootstrapState>("get_bootstrap_state");
}
