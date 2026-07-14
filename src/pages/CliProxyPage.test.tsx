import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as cliProxyApi from "../api/cliproxy";
import { CliProxyPage } from "./CliProxyPage";

vi.mock("../api/cliproxy", async (importOriginal) => {
  const actual = await importOriginal<typeof cliProxyApi>();
  return {
    ...actual,
    getCliProxyStatus: vi.fn(),
    startCliProxy: vi.fn(),
    stopCliProxy: vi.fn(),
    restartCliProxy: vi.fn(),
    openCliProxyManagement: vi.fn(),
  };
});

function renderPage() {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: false } } });
  return render(<QueryClientProvider client={client}><CliProxyPage /></QueryClientProvider>);
}

beforeEach(() => vi.clearAllMocks());
afterEach(() => cleanup());

test("browser preview cannot pretend to control the local service", async () => {
  vi.mocked(cliProxyApi.getCliProxyStatus).mockResolvedValue({
    runtimeAvailable: false,
    state: "stopped",
    version: null,
    baseUrl: "http://127.0.0.1:8317/v1",
    managementAvailable: false,
    recentLogs: [],
  });

  renderPage();

  expect(await screen.findByText("仅桌面应用可用")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /启动核心/ })).toBeDisabled();
  expect(screen.getByRole("button", { name: /打开 Management Center/ })).toBeDisabled();
  expect(cliProxyApi.startCliProxy).not.toHaveBeenCalled();
});

test("running service exposes real controls and redacted recent logs", async () => {
  vi.mocked(cliProxyApi.getCliProxyStatus).mockResolvedValue({
    runtimeAvailable: true,
    state: "running",
    version: "6.6.0",
    baseUrl: "http://127.0.0.1:8317/v1",
    managementAvailable: true,
    recentLogs: [{ timestamp: "2026-07-14T12:00:00Z", level: "info", message: "health check passed" }],
  });
  vi.mocked(cliProxyApi.restartCliProxy).mockResolvedValue();

  renderPage();

  expect(await screen.findByText("版本 6.6.0")).toBeInTheDocument();
  expect(screen.getByText("health check passed")).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: /重启/ }));
  await waitFor(() => expect(cliProxyApi.restartCliProxy).toHaveBeenCalledOnce());
});

test("does not report a failed action as successful", async () => {
  vi.mocked(cliProxyApi.getCliProxyStatus).mockResolvedValue({
    runtimeAvailable: true,
    state: "stopped",
    version: "6.6.0",
    baseUrl: "http://127.0.0.1:8317/v1",
    managementAvailable: false,
    recentLogs: [],
  });
  vi.mocked(cliProxyApi.startCliProxy).mockRejectedValue(new Error("端口已被占用"));

  renderPage();
  const startButton = await screen.findByRole("button", { name: /启动核心/ });
  await waitFor(() => expect(startButton).toBeEnabled());
  fireEvent.click(startButton);

  expect(await screen.findByRole("alert")).toHaveTextContent("端口已被占用");
  expect(screen.queryByText("启动成功")).not.toBeInTheDocument();
});
