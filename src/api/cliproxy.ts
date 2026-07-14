import { invoke } from "@tauri-apps/api/core";

export type CliProxyLifecycleState = "stopped" | "starting" | "running" | "stopping" | "failed";

export type CliProxyLogEntry = {
  timestamp: string;
  level: "info" | "warn" | "error";
  message: string;
};

export type CliProxyError = {
  code: string;
  message: string;
  userAction?: string | null;
  detailsId?: string | null;
};

export type CliProxyStatus = {
  runtimeAvailable: boolean;
  state: CliProxyLifecycleState;
  version: string | null;
  baseUrl: string;
  managementAvailable: boolean;
  recentLogs: CliProxyLogEntry[];
  lastError?: CliProxyError | null;
};

const browserFallback: CliProxyStatus = {
  runtimeAvailable: false,
  state: "stopped",
  version: null,
  baseUrl: "http://127.0.0.1:8317/v1",
  managementAvailable: false,
  recentLogs: [],
};

function isTauriRuntime() {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

function requireTauriRuntime() {
  if (!isTauriRuntime()) throw new Error("此操作只能在 Veyxis 桌面应用中执行。");
}

export async function getCliProxyStatus(): Promise<CliProxyStatus> {
  if (!isTauriRuntime()) return browserFallback;
  const status = await invoke<Omit<CliProxyStatus, "runtimeAvailable">>("get_cliproxy_status");
  return { ...status, runtimeAvailable: true };
}

export async function startCliProxy(): Promise<void> {
  requireTauriRuntime();
  await invoke("start_cliproxy");
}

export async function stopCliProxy(): Promise<void> {
  requireTauriRuntime();
  await invoke("stop_cliproxy");
}

export async function restartCliProxy(): Promise<void> {
  requireTauriRuntime();
  await invoke("restart_cliproxy");
}

export async function openCliProxyManagement(): Promise<void> {
  requireTauriRuntime();
  await invoke("open_cliproxy_management");
}
