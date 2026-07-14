import {
  Activity,
  Blocks,
  Bot,
  Braces,
  Cable,
  ChevronLeft,
  FileKey,
  LayoutDashboard,
  Network,
  ScrollText,
  Settings,
} from "lucide-react";
import { NavLink, Outlet } from "react-router";
import { useUiStore } from "../app/store";

const navigation = [
  { to: "/", label: "概览", icon: LayoutDashboard, end: true },
  { to: "/cliproxy", label: "API 代理", icon: Cable },
  { to: "/providers", label: "CLI 配置", icon: Braces },
  { to: "/mcp", label: "MCP", icon: Blocks },
  { to: "/skills", label: "Skills", icon: Bot },
  { to: "/credentials", label: "凭证转换", icon: FileKey },
  { to: "/network", label: "网络代理", icon: Network },
  { to: "/logs", label: "日志", icon: ScrollText },
  { to: "/settings", label: "设置", icon: Settings },
];

export function AppShell() {
  const { sidebarCollapsed, toggleSidebar } = useUiStore();

  return (
    <div className={sidebarCollapsed ? "app-shell sidebar-collapsed" : "app-shell"}>
      <aside className="sidebar">
        <div className="brand">
          <div className="brand-mark"><Activity size={19} strokeWidth={2.4} /></div>
          <div className="brand-copy">
            <strong>Veyxis</strong>
            <span>LOCAL CONTROL</span>
          </div>
        </div>

        <nav aria-label="主导航">
          {navigation.map(({ to, label, icon: Icon, end }) => (
            <NavLink key={to} to={to} end={end} className={({ isActive }) => isActive ? "nav-item active" : "nav-item"}>
              <Icon size={18} />
              <span>{label}</span>
            </NavLink>
          ))}
        </nav>

        <div className="sidebar-footer">
          <div className="privacy-note">
            <span className="status-dot" />
            <div><strong>本地模式</strong><span>无遥测 · 默认直连</span></div>
          </div>
          <button type="button" className="collapse-button" onClick={toggleSidebar} aria-label="折叠侧栏">
            <ChevronLeft size={17} />
          </button>
        </div>
      </aside>
      <main className="workspace"><Outlet /></main>
    </div>
  );
}
