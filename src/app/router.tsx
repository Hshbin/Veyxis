import { createBrowserRouter } from "react-router";
import { AppShell } from "../components/AppShell";
import { DashboardPage } from "../pages/DashboardPage";
import { PlaceholderPage } from "../pages/PlaceholderPage";
import { NotFoundPage } from "../pages/NotFoundPage";
import { CliProxyPage } from "../pages/CliProxyPage";

const routes = [
  ["providers", "CLI 配置", "安全切换 Codex、Claude Code 与 Gemini CLI 的 Provider。"],
  ["mcp", "MCP", "在多个 CLI 之间管理 MCP 服务配置。"],
  ["skills", "Skills", "管理本地 Skills，并控制各 CLI 的启用状态。"],
  ["credentials", "凭证转换", "完全离线转换 CPA 与 sub2api 凭证格式。"],
  ["network", "网络代理", "可选的 Mihomo 出口；默认关闭并保持直连。"],
  ["logs", "日志", "查看经过敏感信息脱敏的本地运行日志。"],
  ["settings", "设置", "管理更新偏好、数据目录和安全选项。"],
] as const;

export const router = createBrowserRouter([
  {
    path: "/",
    element: <AppShell />,
    children: [
      { index: true, element: <DashboardPage /> },
      { path: "cliproxy", element: <CliProxyPage /> },
      ...routes.map(([path, title, description]) => ({
        path,
        element: <PlaceholderPage title={title} description={description} />,
      })),
      { path: "*", element: <NotFoundPage /> },
    ],
  },
]);
