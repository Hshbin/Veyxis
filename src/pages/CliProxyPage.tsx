import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Activity, ArrowUpRight, CircleStop, Copy, Play, RefreshCw, TerminalSquare } from "lucide-react";
import { useState } from "react";
import {
  getCliProxyStatus,
  openCliProxyManagement,
  restartCliProxy,
  startCliProxy,
  stopCliProxy,
  type CliProxyLifecycleState,
} from "../api/cliproxy";

const stateLabels: Record<CliProxyLifecycleState, string> = {
  stopped: "已停止",
  starting: "正在启动",
  running: "运行中",
  stopping: "正在停止",
  failed: "启动失败",
};

function errorMessage(error: unknown) {
  if (typeof error === "string") return error;
  if (error && typeof error === "object" && "message" in error) return String(error.message);
  return "操作失败，请查看最近日志。";
}

export function CliProxyPage() {
  const queryClient = useQueryClient();
  const [notice, setNotice] = useState<string | null>(null);
  const statusQuery = useQuery({
    queryKey: ["cliproxy", "status"],
    queryFn: getCliProxyStatus,
    refetchInterval: (query) => {
      const state = query.state.data?.state;
      return state === "starting" || state === "stopping" ? 1_000 : 5_000;
    },
  });

  const runAction = useMutation({
    mutationFn: async (action: "start" | "stop" | "restart" | "management") => {
      setNotice(null);
      if (action === "start") await startCliProxy();
      if (action === "stop") await stopCliProxy();
      if (action === "restart") await restartCliProxy();
      if (action === "management") await openCliProxyManagement();
      return action;
    },
    onSuccess: async (action) => {
      if (action === "management") setNotice("Management Center 已打开。");
      await queryClient.invalidateQueries({ queryKey: ["cliproxy", "status"] });
    },
  });

  const status = statusQuery.data;
  const state = status?.state ?? "stopped";
  const desktopReady = status?.runtimeAvailable === true;
  const transitioning = state === "starting" || state === "stopping" || runAction.isPending;
  const displayedError = runAction.error
    ? errorMessage(runAction.error)
    : statusQuery.error
      ? errorMessage(statusQuery.error)
      : status?.lastError?.message;

  async function copyBaseUrl() {
    setNotice(null);
    try {
      if (!status?.baseUrl || !navigator.clipboard?.writeText) throw new Error("当前环境无法访问剪贴板。");
      await navigator.clipboard.writeText(status.baseUrl);
      setNotice("Base URL 已复制。");
    } catch (error) {
      setNotice(errorMessage(error));
    }
  }

  return (
    <div className="page cliproxy-page">
      <header className="page-header reveal">
        <div>
          <p className="eyebrow">LOCAL SERVICE / CLIPROXYAPI</p>
          <h1>本地 API 核心，<br /><em>状态始终可见。</em></h1>
        </div>
        <div className="header-status"><span className="status-dot" />{desktopReady ? stateLabels[state] : "仅桌面应用可用"}</div>
      </header>

      <section className="hero-grid reveal delay-1">
        <article className="primary-card">
          <div className="card-kicker"><Activity size={16} /> CORE STATUS</div>
          <div className="primary-status">
            <span className="signal-ring"><span style={{ background: state === "running" ? "var(--acid)" : undefined }} /></span>
            <div><p>CLIProxyAPI</p><h2>{statusQuery.isPending ? "正在读取状态" : stateLabels[state]}</h2></div>
          </div>
          <p className="card-description">
            {desktopReady
              ? "核心只监听 127.0.0.1。启动、停止和重启均由桌面端受控执行。"
              : "当前是浏览器预览，不会启动本地进程，也不会模拟成功结果。请在 Veyxis 桌面应用中操作。"}
          </p>
          <div className="button-row">
            {state === "running" ? (
              <button className="button primary" type="button" disabled={!desktopReady || transitioning} onClick={() => runAction.mutate("stop")}><CircleStop size={15} />停止核心</button>
            ) : (
              <button className="button primary" type="button" disabled={!desktopReady || transitioning} onClick={() => runAction.mutate("start")}><Play size={15} />启动核心</button>
            )}
            <button className="button ghost" type="button" disabled={!desktopReady || state !== "running" || transitioning} onClick={() => runAction.mutate("restart")}><RefreshCw size={15} />重启</button>
          </div>
        </article>

        <article className="network-card">
          <div className="card-kicker"><TerminalSquare size={16} /> LOCAL ENDPOINT</div>
          <div style={{ marginTop: 66 }}>
            <p style={{ color: "#9fafa8", fontSize: 9, letterSpacing: ".16em" }}>BASE URL</p>
            <strong style={{ display: "block", overflowWrap: "anywhere", fontSize: 14 }}>{status?.baseUrl ?? "读取中"}</strong>
          </div>
          <div className="safety-copy" style={{ marginTop: 52 }}>
            <div><strong>版本 {status?.version ?? "未知"}</strong><p>Management Center {status?.managementAvailable ? "已就绪" : "尚不可用"}</p></div>
          </div>
        </article>
      </section>

      {displayedError && (
        <section className="placeholder-panel" role="alert" style={{ marginTop: 28, boxShadow: "7px 7px 0 var(--rust)" }}>
          <TerminalSquare size={22} />
          <div>
            <strong>{status?.lastError?.code ?? "操作失败"}</strong>
            <p>{displayedError}</p>
            {status?.lastError?.userAction && <span>{status.lastError.userAction}</span>}
          </div>
        </section>
      )}

      <section className="quick-actions reveal delay-2">
        <button type="button" disabled={!desktopReady || state !== "running" || !status?.managementAvailable || transitioning} onClick={() => runAction.mutate("management")}>
          <span><ArrowUpRight size={17} />打开 Management Center</span><small>仅打开受控的本地页面</small>
        </button>
        <button type="button" disabled={!status?.baseUrl} onClick={copyBaseUrl}>
          <span><Copy size={17} />复制 Base URL</span><small>{status?.baseUrl}</small>
        </button>
      </section>

      {notice && <p role="status" style={{ color: "var(--forest)", fontSize: 10, marginTop: 14 }}>{notice}</p>}

      <section className="status-section reveal delay-3">
        <div className="section-heading"><div><p className="eyebrow">REDACTED OUTPUT</p><h2>最近日志</h2></div><span>仅显示 Rust 层脱敏后的消息</span></div>
        <div style={{ border: "1px solid var(--ink)", background: "rgba(255,255,255,.3)" }}>
          {status?.recentLogs.length ? status.recentLogs.map((entry, index) => (
            <div key={`${entry.timestamp}-${index}`} style={{ display: "grid", gridTemplateColumns: "150px 56px 1fr", gap: 16, padding: "13px 16px", borderBottom: index === status.recentLogs.length - 1 ? 0 : "1px solid var(--line)", fontSize: 9 }}>
              <time style={{ color: "var(--muted)" }}>{entry.timestamp}</time>
              <strong style={{ color: entry.level === "error" ? "var(--rust)" : "var(--forest)" }}>{entry.level.toUpperCase()}</strong>
              <span style={{ overflowWrap: "anywhere" }}>{entry.message}</span>
            </div>
          )) : <p style={{ margin: 0, padding: 22, color: "var(--muted)", fontSize: 10 }}>暂无运行日志。</p>}
        </div>
      </section>
    </div>
  );
}
