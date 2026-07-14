import { useMutation, useQuery } from "@tanstack/react-query";
import { ArrowUpRight, Cable, Copy, Network, RefreshCw, ShieldCheck } from "lucide-react";
import { getBootstrapState } from "../api/bootstrap";
import { getCliProxyStatus, openCliProxyManagement, type CliProxyLifecycleState } from "../api/cliproxy";

const stateLabels: Record<CliProxyLifecycleState, string> = {
  stopped: "已停止",
  starting: "正在启动",
  running: "运行中",
  stopping: "正在停止",
  failed: "启动失败",
};

export function DashboardPage() {
  const bootstrap = useQuery({ queryKey: ["bootstrap"], queryFn: getBootstrapState });
  const cliProxy = useQuery({
    queryKey: ["cliproxy", "status"],
    queryFn: getCliProxyStatus,
    refetchInterval: 5_000,
  });
  const openManagement = useMutation({ mutationFn: openCliProxyManagement });
  const status = cliProxy.data;
  const isConnected = status?.runtimeAvailable === true;
  const stateLabel = cliProxy.isPending
    ? "正在读取"
    : isConnected
      ? stateLabels[status.state]
      : "未连接桌面运行时";
  const managementReady = isConnected && status.state === "running" && status.managementAvailable;
  const services = [
    { label: "CLIProxyAPI", value: stateLabel, tone: status?.state === "running" ? "safe" : "neutral" },
    { label: "核心版本", value: isConnected ? (status.version ?? "未知") : "未连接", tone: "neutral" },
    { label: "本地地址", value: status?.baseUrl ?? "http://127.0.0.1:8317/v1", tone: "mono" },
    { label: "Management", value: managementReady ? "可用" : "不可用", tone: managementReady ? "safe" : "neutral" },
  ] as const;

  return (
    <div className="page dashboard-page">
      <header className="page-header reveal">
        <div>
          <p className="eyebrow">CONTROL SURFACE / 01</p>
          <h1>本地基础设施，<br /><em>保持可见。</em></h1>
        </div>
        <div className="header-status"><span className="status-dot" />默认直连</div>
      </header>

      <section className="hero-grid reveal delay-1">
        <article className="primary-card">
          <div className="card-kicker"><Cable size={16} /> API PROXY</div>
          <div className="primary-status">
            <span className="signal-ring"><span style={{ background: status?.state === "running" ? "var(--acid)" : undefined }} /></span>
            <div><p>CLIProxyAPI</p><h2>{stateLabel}</h2></div>
          </div>
          <p className="card-description">
            {isConnected
              ? `本地核心 ${status.version ?? "版本未知"}，Management Center ${managementReady ? "已就绪" : "当前不可用"}。`
              : "浏览器预览未连接桌面运行时，不会模拟本地核心状态或执行受控操作。"}
          </p>
          <div className="button-row">
            <button className="button primary" type="button" disabled>启动核心</button>
            <button className="button ghost" type="button" disabled><RefreshCw size={15} /> 检查更新</button>
          </div>
        </article>

        <article className="network-card">
          <div className="card-kicker"><Network size={16} /> EGRESS</div>
          <div className="route-visual" aria-label="当前流量直连">
            <span>CLI</span><i /><span>CPA</span><i /><span className="route-active">直连</span>
          </div>
          <div className="safety-copy"><ShieldCheck size={20} /><div><strong>没有隐式代理</strong><p>Mihomo 保持关闭，系统网络未修改。</p></div></div>
        </article>
      </section>

      <section className="status-section reveal delay-2">
        <div className="section-heading"><div><p className="eyebrow">RUNTIME</p><h2>当前状态</h2></div><span>{bootstrap.data?.version ?? "正在读取"}</span></div>
        <div className="status-grid">
          {services.map((service) => <article key={service.label} className="status-card"><span>{service.label}</span><strong className={service.tone}>{service.value}</strong></article>)}
        </div>
      </section>

      <section className="quick-actions reveal delay-3">
        <button type="button" disabled={!managementReady || openManagement.isPending} onClick={() => openManagement.mutate()}><span><ArrowUpRight size={17} />打开 Management Center</span><small>{managementReady ? "打开受控本地页面" : "核心运行且面板就绪后可用"}</small></button>
        <button type="button" disabled><span><Copy size={17} />复制本地连接信息</span><small>密钥由 Keychain 托管</small></button>
      </section>
      {openManagement.error && <p role="alert" className="card-description">打开 Management Center 失败。</p>}
    </div>
  );
}
