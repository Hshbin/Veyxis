import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as cliProxyApi from "../api/cliproxy";
import { DashboardPage } from "./DashboardPage";

vi.mock("../api/cliproxy", async (importOriginal) => {
  const actual = await importOriginal<typeof cliProxyApi>();
  return { ...actual, getCliProxyStatus: vi.fn(), openCliProxyManagement: vi.fn() };
});

function renderPage() {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: false } } });
  return render(<QueryClientProvider client={client}><DashboardPage /></QueryClientProvider>);
}

beforeEach(() => vi.clearAllMocks());
afterEach(() => cleanup());

test("shows direct networking as the safe default", async () => {
  vi.mocked(cliProxyApi.getCliProxyStatus).mockResolvedValue({
    runtimeAvailable: false,
    state: "stopped",
    version: null,
    baseUrl: "http://127.0.0.1:8317/v1",
    managementAvailable: false,
    recentLogs: [],
  });
  renderPage();
  expect(screen.getAllByText("直连").length).toBeGreaterThan(0);
  expect(screen.getByText("Mihomo 保持关闭，系统网络未修改。")).toBeInTheDocument();
  expect(await screen.findByText("0.1.0-dev")).toBeInTheDocument();
  expect(await screen.findAllByText("未连接桌面运行时")).not.toHaveLength(0);
  expect(screen.getByRole("button", { name: /打开 Management Center/ })).toBeDisabled();
});

test("shows the real core state and only opens an available Management Center", async () => {
  vi.mocked(cliProxyApi.getCliProxyStatus).mockResolvedValue({
    runtimeAvailable: true,
    state: "running",
    version: "6.6.0",
    baseUrl: "http://127.0.0.1:8317/v1",
    managementAvailable: true,
    recentLogs: [],
  });
  vi.mocked(cliProxyApi.openCliProxyManagement).mockResolvedValue();
  renderPage();

  expect(await screen.findAllByText("运行中")).not.toHaveLength(0);
  expect(screen.getByText("6.6.0")).toBeInTheDocument();
  expect(screen.getByText("可用")).toBeInTheDocument();
  const managementButton = screen.getByRole("button", { name: /打开 Management Center/ });
  await waitFor(() => expect(managementButton).toBeEnabled());
  fireEvent.click(managementButton);
  await waitFor(() => expect(cliProxyApi.openCliProxyManagement).toHaveBeenCalledOnce());
});
