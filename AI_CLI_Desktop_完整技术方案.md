# AI CLI Desktop 完整技术方案

> **文档版本**：v1.0
> **调研基准日期**：2026-07-14
> **目标平台**：macOS（第一阶段 Apple Silicon，后续兼容 Intel）
> **技术栈**：Tauri 2 + Rust + React + TypeScript
> **项目定位**：一个干净、无广告、无购买导流、默认直连的 AI CLI 本地管理客户端

---

## 1. 项目概述

### 1.1 产品目标

开发一个 macOS 桌面客户端，将以下能力统一到一个本地应用中：

1. **CLIProxyAPI 桌面化**
   - 内置官方 CLIProxyAPI 核心；
   - 自动完成启动、停止、重启、健康检查；
   - 复用官方 Management Center；
   - 管理多账号、轮询、会话粘性、失败重试和额度状态；
   - CLIProxyAPI 核心可以独立更新和回滚。

2. **可选网络代理**
   - 内置 Mihomo 核心；
   - 默认不启动、默认不代理、默认不修改系统网络；
   - 用户可以主动选择让 CLIProxyAPI 使用 Mihomo；
   - 系统代理与 CLIProxyAPI 出口代理相互独立；
   - 第一阶段不做 TUN。

3. **凭证格式转换**
   - 在客户端中提供 CPA 与 sub2api 凭证格式转换；
   - 功能参考 `semyin/cvt`；
   - 所有转换完全在本机完成；
   - 不上传、不记录、不缓存 Token；
   - 因上游仓库当前未看到明确 LICENSE，不直接复制其代码与界面，而是根据公开格式说明独立实现。

4. **CLI 配置管理**
   - 提供类似 CC Switch 的 Provider、MCP、Skills、Prompts 和配置备份能力；
   - 不把完整 CC Switch 应用作为 sidecar；
   - 不整仓 Fork 后直接长期硬合并；
   - 只实现独立的兼容管理模块；
   - 选择性跟踪 CC Switch 上游关于配置格式和稳定性的重要更新。

5. **干净的软件边界**
   - 不包含广告、赞助、返利、优惠码、机场购买、套餐购买、第三方账号商城；
   - 不默认启用遥测和 Analytics；
   - 不静默改变用户网络出口；
   - 不覆盖用户的官方登录状态；
   - 不把账号凭据上传到任何云端。

---

## 2. 核心设计原则

### 2.1 默认直连

首次启动时必须满足：

- Mihomo 不自动启动；
- macOS 系统代理保持原状态；
- CLIProxyAPI 的 `proxy-url` 为空；
- 不自动开启故障转移；
- 不因为检测到代理可用而自动切换出口。

默认链路：

```text
Codex / Claude Code / Gemini CLI
                │
                ▼
       CLIProxyAPI 127.0.0.1:8317
                │
                ▼
              直连
```

只有用户明确选择“使用内置 Mihomo”后，才变成：

```text
Codex / Claude Code / Gemini CLI
                │
                ▼
       CLIProxyAPI 127.0.0.1:8317
                │
                ▼
        Mihomo 127.0.0.1:7890
                │
                ▼
           用户选择的节点
```

### 2.2 上游核心不魔改

以下项目尽量保持为官方原始构建：

- CLIProxyAPI；
- CLIProxyAPI Management Center；
- Mihomo。

桌面客户端通过进程、HTTP API、配置文件与它们交互，不直接修改核心代码。

### 2.3 功能解耦

四类更新相互独立：

| 组件 | 更新来源 | 更新方式 |
|---|---|---|
| Tauri 客户端 | 本项目自己的 GitHub Releases | Tauri Updater |
| CLIProxyAPI | `router-for-me/CLIProxyAPI` 官方 Releases | 独立下载、校验、替换、回滚 |
| Management Center | `router-for-me/Cli-Proxy-API-Management-Center` 官方 Releases | 独立更新 HTML |
| Mihomo | MetaCubeX 官方 Release 资产 | 独立下载、校验、替换、回滚 |
| CC Switch 兼容层 | 人工选择性移植 | 随客户端版本发布 |
| 凭证转换器 | 本项目源码 | 随客户端版本发布 |

### 2.4 最小权限

- Sidecar 启动权限只授予明确的二进制名称；
- 凭证转换页面不拥有 Shell、网络或全局文件系统权限；
- 默认只监听 `127.0.0.1`；
- Management API 禁止远程访问；
- Mihomo External Controller 只监听本机并设置随机 Secret；
- 不给 WebView 暴露任意命令执行能力。

---

## 3. 范围定义

## 3.1 第一阶段必须实现

### CLIProxyAPI

- 内置 Apple Silicon 官方二进制；
- 启动、停止、重启；
- 自动生成安全配置；
- 内置或本地缓存官方 Management Center；
- 查看运行状态和最近日志；
- 菜单栏控制；
- 防止重复启动；
- 端口冲突检测；
- 核心独立更新；
- 更新失败自动回滚；
- 一键复制本地 Base URL 和 API Key。

### 网络代理

- 内置 Mihomo 官方二进制；
- Mihomo 默认关闭；
- 导入订阅；
- 更新订阅；
- 节点和分组读取；
- 手动选择节点；
- 延迟测试；
- CLIProxyAPI 出口可选：
  - 直连；
  - 内置 Mihomo；
  - 自定义 HTTP/SOCKS 代理；
- 不做 TUN；
- 系统代理可以放到第二阶段。

### 凭证转换

- CPA auth JSON → sub2api DataPayload；
- sub2api DataPayload → 多个 CPA auth JSON；
- 支持：
  - 粘贴 JSON；
  - 单个文件；
  - 多文件；
  - JSON 数组；
  - NDJSON；
  - 连续 JSON 对象；
- 导出单 JSON 或 ZIP；
- 默认脱敏预览；
- 离开页面自动清空。

### CLI 配置管理

第一阶段只支持：

- Codex；
- Claude Code；
- Gemini CLI。

提供：

- Provider 配置；
- 本地 CLIProxyAPI 预设；
- 官方直连模式；
- 用户自定义兼容 API；
- 配置备份和恢复；
- 原子写入；
- MCP 基础管理；
- Skills 基础管理；
- 不覆盖官方 OAuth 凭据。

## 3.2 第二阶段

- macOS 系统代理；
- 开机启动；
- Intel macOS；
- Prompts 管理；
- 项目配置快照；
- CLI 会话浏览；
- 更完善的 MCP/Skills 双向同步；
- 更新通道和版本锁定；
- 国际化。

## 3.3 明确不做

- 不做 TUN；
- 不做机场购买或订阅商城；
- 不做账号买卖；
- 不做云端账号同步；
- 不做远程 Management API；
- 不做自动上传凭证到 sub2api；
- 不做静默代理切换；
- 不做静默执行文件更新；
- 不重新实现 CLIProxyAPI 协议转换核心；
- 不复制 CC Switch 的代理服务；
- 不直接嵌入 CVT 在线网页；
- 不默认收集使用统计。

---

## 4. 总体架构

```mermaid
flowchart TB
    UI[React / TypeScript 主界面]
    TAURI[Tauri 2 / Rust 应用层]
    DB[(SQLite)]
    KEYCHAIN[macOS Keychain]
    CPA[CLIProxyAPI Sidecar]
    PANEL[Management Center HTML]
    MIHOMO[Mihomo Sidecar]
    CODEX[Codex 配置]
    CLAUDE[Claude Code 配置]
    GEMINI[Gemini CLI 配置]
    CVT[本地凭证转换模块]

    UI --> TAURI
    UI --> CVT
    TAURI --> DB
    TAURI --> KEYCHAIN
    TAURI --> CPA
    TAURI --> MIHOMO
    CPA --> PANEL
    TAURI --> CODEX
    TAURI --> CLAUDE
    TAURI --> GEMINI
```

## 4.1 运行时结构

```text
主进程：Tauri / Rust
├── ProcessSupervisor
│   ├── CLIProxyAPI Process
│   └── Mihomo Process（按需启动）
├── ConfigManager
├── UpdateManager
├── CredentialConverter
├── CliConfigManager
├── BackupManager
├── SecretStore
├── HealthMonitor
└── TrayManager
```

## 4.2 进程边界

### CLIProxyAPI

- 长驻子进程；
- 监听 `127.0.0.1:8317`；
- 提供兼容 API；
- 提供 `/v0/management`；
- 提供 `/management.html`。

### Mihomo

- 可选长驻子进程；
- 默认不启动；
- Mixed Port 默认 `127.0.0.1:7890`；
- External Controller 默认 `127.0.0.1:9090`；
- 仅在用户开启相关能力时运行。

### CVT 转换器

- 不是子进程；
- 直接作为前端/本地 Rust 模块；
- 不需要网络；
- 不需要 Node 运行时；
- 不需要单独更新器。

### CC Switch 兼容层

- 不是独立应用；
- 不启动 CC Switch 二进制；
- 作为本项目的一组 Rust 服务和 React 页面；
- 只管理 CLI 配置、MCP、Skills、Prompts、备份。

---

## 5. 技术选型

## 5.1 桌面框架

- Tauri 2；
- Rust；
- React；
- TypeScript；
- Vite；
- pnpm。

原因：

- 原生体积较小；
- 支持 sidecar；
- 支持 macOS 菜单栏；
- 有权限 capability 模型；
- 有官方 updater；
- Rust 适合进程、文件和原子更新管理。

## 5.2 前端

建议：

- React 18/19；
- React Router；
- TanStack Query；
- Zustand；
- Tailwind CSS；
- shadcn/ui 或自研简洁组件；
- Monaco Editor 仅用于高级配置编辑页，可延后加入。

状态分层：

```text
远程/运行态：TanStack Query
界面态：Zustand
持久设置：Rust + SQLite/JSON
敏感信息：macOS Keychain
```

## 5.3 Rust 依赖建议

```toml
tauri
tauri-plugin-shell
tauri-plugin-dialog
tauri-plugin-fs
tauri-plugin-opener
tauri-plugin-autostart
tauri-plugin-single-instance
tauri-plugin-updater

tokio
reqwest
serde
serde_json
serde_yaml
toml
rusqlite
zip
sha2
uuid
rand
keyring
tracing
tracing-subscriber
thiserror
anyhow
fs2
tempfile
regex
semver
```

说明：

- 前端不直接拥有 Shell 权限；
- 核心操作尽量通过 Rust command；
- 所有路径和参数在 Rust 层校验。

---

## 6. 项目目录结构

```text
ai-cli-desktop/
├── src/
│   ├── app/
│   │   ├── router.tsx
│   │   ├── store.ts
│   │   └── query-client.ts
│   ├── pages/
│   │   ├── Dashboard/
│   │   ├── CliProxy/
│   │   ├── Providers/
│   │   ├── Credentials/
│   │   ├── Network/
│   │   ├── Mcp/
│   │   ├── Skills/
│   │   ├── Logs/
│   │   └── Settings/
│   ├── components/
│   ├── api/
│   ├── types/
│   └── utils/
│
├── src-tauri/
│   ├── src/
│   │   ├── lib.rs
│   │   ├── commands/
│   │   │   ├── cliproxy.rs
│   │   │   ├── mihomo.rs
│   │   │   ├── updates.rs
│   │   │   ├── credentials.rs
│   │   │   ├── providers.rs
│   │   │   └── system.rs
│   │   ├── process/
│   │   │   ├── supervisor.rs
│   │   │   ├── cliproxy.rs
│   │   │   └── mihomo.rs
│   │   ├── config/
│   │   │   ├── app.rs
│   │   │   ├── cliproxy.rs
│   │   │   ├── mihomo.rs
│   │   │   ├── codex.rs
│   │   │   ├── claude.rs
│   │   │   └── gemini.rs
│   │   ├── update/
│   │   │   ├── manifest.rs
│   │   │   ├── downloader.rs
│   │   │   ├── verifier.rs
│   │   │   ├── installer.rs
│   │   │   └── rollback.rs
│   │   ├── credential/
│   │   │   ├── parser.rs
│   │   │   ├── cpa.rs
│   │   │   ├── sub2api.rs
│   │   │   └── archive.rs
│   │   ├── cli_config/
│   │   │   ├── provider.rs
│   │   │   ├── atomic_write.rs
│   │   │   ├── backup.rs
│   │   │   ├── mcp.rs
│   │   │   └── skills.rs
│   │   ├── storage/
│   │   │   ├── db.rs
│   │   │   ├── migrations.rs
│   │   │   └── keychain.rs
│   │   ├── health/
│   │   ├── tray/
│   │   ├── logging/
│   │   └── errors.rs
│   │
│   ├── binaries/
│   │   ├── cli-proxy-api-aarch64-apple-darwin
│   │   └── mihomo-aarch64-apple-darwin
│   ├── resources/
│   │   ├── management.html
│   │   ├── defaults/
│   │   └── licenses/
│   ├── capabilities/
│   │   ├── main.json
│   │   └── credential-converter.json
│   ├── icons/
│   ├── Cargo.toml
│   ├── build.rs
│   └── tauri.conf.json
│
├── scripts/
│   ├── fetch-cliproxy.sh
│   ├── fetch-management-center.sh
│   ├── fetch-mihomo.sh
│   ├── generate-component-manifest.ts
│   ├── verify-assets.sh
│   └── build-macos.sh
│
├── manifests/
│   ├── components.lock.json
│   └── allowed-assets.json
│
├── tests/
│   ├── fixtures/
│   │   ├── codex/
│   │   ├── claude/
│   │   ├── gemini/
│   │   ├── cpa/
│   │   └── sub2api/
│   ├── integration/
│   └── e2e/
│
├── THIRD_PARTY_LICENSES.md
├── SECURITY.md
├── PRIVACY.md
├── LICENSE
└── README.md
```

---

## 7. macOS 数据目录

## 7.1 应用数据

```text
~/Library/Application Support/AI CLI Desktop/
├── app.db
├── settings.json
├── versions.json
├── state/
│   ├── process-state.json
│   └── network-state.json
├── bin/
│   ├── cli-proxy-api
│   ├── cli-proxy-api.backup
│   ├── mihomo
│   └── mihomo.backup
├── panel/
│   ├── management.html
│   └── management.html.backup
├── mihomo/
│   ├── config.yaml
│   ├── subscriptions/
│   ├── providers/
│   └── cache/
├── backups/
│   ├── codex/
│   ├── claude/
│   ├── gemini/
│   └── app/
├── update-cache/
└── logs/
```

## 7.2 CLIProxyAPI 数据

继续沿用官方目录：

```text
~/.cli-proxy-api/
├── config.yaml
├── *.json
└── logs/
```

原因：

- 与官方 CLIProxyAPI 兼容；
- 用户卸载本客户端后仍能使用官方二进制；
- 不迁移、不复制 OAuth 凭据；
- 减少账号文件损坏风险。

## 7.3 CLI 工具原生目录

```text
~/.codex/
~/.claude/
~/.gemini/
```

客户端只做兼容读写，不改变这些工具的标准目录。

---

## 8. CLIProxyAPI 模块设计

## 8.1 二进制策略

App 包内保留保底版本：

```text
AI CLI Desktop.app/
└── Contents/Resources/
    └── binaries/
        └── cli-proxy-api-aarch64-apple-darwin
```

运行时优先使用：

```text
~/Library/Application Support/AI CLI Desktop/bin/cli-proxy-api
```

选择逻辑：

```text
运行目录新版存在且验证通过
           │
           ├── 是：使用运行目录版本
           └── 否：复制并使用 App 内保底版本
```

不要运行时修改签名后的 `.app` 包内容。

## 8.2 默认配置

首次启动生成：

```yaml
host: "127.0.0.1"
port: 8317

auth-dir: "~/.cli-proxy-api"

api-keys:
  - "<随机生成的本地 API Key>"

remote-management:
  allow-remote: false
  secret-key: "<随机管理密钥>"
  disable-control-panel: false
  disable-auto-update-panel: true
  panel-github-repository: "https://github.com/router-for-me/Cli-Proxy-API-Management-Center"

debug: false
logging-to-file: true

request-retry: 3
max-retry-interval: 30
```

注意：

- `host` 必须显式设为 `127.0.0.1`；
- `allow-remote` 必须为 `false`；
- Management API 需要配置 `secret-key`；
- 第一阶段由客户端控制 Management Center 更新，因此关闭面板自动更新；
- 不默认填写 `proxy-url`。

## 8.3 Management Center

推荐本地打包方式：

```text
src-tauri/resources/management.html
              │
              ▼
首次运行复制
              │
              ▼
Application Support/.../panel/management.html
```

启动 CLIProxyAPI 时设置：

```text
MANAGEMENT_STATIC_PATH=/绝对路径/AI CLI Desktop/panel
```

优点：

- 断网可打开；
- 页面版本可锁定；
- 不在运行时加载未知远程 JS；
- 更新前可以审查和校验；
- 符合凭证管理页面的安全要求。

## 8.4 进程生命周期

状态机：

```mermaid
stateDiagram-v2
    [*] --> Stopped
    Stopped --> Starting: start()
    Starting --> Running: health passed
    Starting --> Failed: timeout / exit
    Running --> Stopping: stop()
    Running --> Failed: unexpected exit
    Stopping --> Stopped: process exited
    Failed --> Starting: retry manually
    Failed --> Stopped: reset
```

启动步骤：

1. 获取进程互斥锁；
2. 检查运行目录二进制；
3. 验证二进制架构和权限；
4. 检查 `8317` 是否占用；
5. 检查配置文件；
6. 启动 sidecar；
7. 读取 stdout/stderr；
8. 轮询本地健康检查；
9. 成功后更新状态；
10. 失败时保存最近日志并提示。

停止步骤：

1. 发送正常终止信号；
2. 等待指定时间；
3. 超时后强制终止；
4. 清理 PID 状态；
5. 不删除配置和账号数据。

## 8.5 健康检查

至少包含：

```text
进程是否仍存活
127.0.0.1:8317 是否监听
GET /management.html 是否成功
GET /v1/models 是否返回可识别响应
```

`/v1/models` 可能需要 API Key，健康检查应携带本地 Key，但日志中不得输出完整 Key。

## 8.6 Management API 调用

客户端需要自行调用 Management API 时：

- Secret 从 Keychain 读取；
- 仅请求 `127.0.0.1`；
- 不把 Secret 暴露给前端日志；
- 前端只获得脱敏后的业务数据；
- 所有 Management API 请求由 Rust 层代理。

---

## 9. Mihomo 模块设计

## 9.1 重要上游注意事项

截至本方案调研日期，MetaCubeX/mihomo 仓库的默认分支页面与代理核心发布分支/Release 展示存在明显差异。因此：

- **禁止根据默认分支源码自动构建或自动识别资产**；
- 只允许从预先批准的官方 Release 规则中选择资产；
- 使用明确的仓库、Tag、资产名、架构和 SHA-256；
- 更新器必须有 allowlist；
- 构建时锁定已人工验证的 Release。

项目应将 Mihomo 当作独立 GPLv3 程序分发，并保留对应许可证和源码获取说明。

## 9.2 默认配置

```yaml
mixed-port: 7890
allow-lan: false
bind-address: "127.0.0.1"

mode: rule
log-level: info
ipv6: true

external-controller: "127.0.0.1:9090"
secret: "<随机 Controller Secret>"
```

第一阶段不启用：

```yaml
tun:
  enable: false
```

## 9.3 网络模式

应用设置：

```text
CLIProxyAPI 网络出口

● 直连
○ 内置 Mihomo
○ 自定义代理
```

### 直连

- Mihomo 可以保持停止；
- CLIProxyAPI 不设置 `proxy-url`；
- 不修改系统代理。

### 内置 Mihomo

- 先启动 Mihomo；
- 健康检查通过；
- CLIProxyAPI `proxy-url` 设为：
  - `socks5://127.0.0.1:7890`，或
  - `http://127.0.0.1:7890`；
- 重载或重启 CLIProxyAPI。

### 自定义代理

用户输入：

```text
http://host:port
https://host:port
socks5://host:port
```

必须：

- 校验协议；
- 不允许注入换行；
- 密码部分存 Keychain；
- UI 默认脱敏；
- 不记录完整 URL。

## 9.4 独立开关

```text
Mihomo 核心运行         开 / 关
CLIProxyAPI 使用 Mihomo  开 / 关
macOS 系统代理           开 / 关（第二阶段）
```

三者不可绑定。

## 9.5 订阅管理

订阅地址属于敏感配置：

- URL 存入 Keychain 或加密字段；
- SQLite 只存显示名称、更新时间和引用 ID；
- 更新时由 Rust 发起；
- 日志不输出完整订阅 URL；
- 禁止将订阅内容上传到本项目服务器。

订阅导入流程：

```text
用户输入订阅地址
        │
        ▼
Rust 下载到临时文件
        │
        ▼
格式校验 / YAML 解析
        │
        ▼
生成本地 Provider 文件
        │
        ▼
原子替换
```

## 9.6 系统代理（第二阶段）

macOS 系统代理功能必须：

1. 读取当前网络服务；
2. 保存修改前状态；
3. 仅修改用户明确选择的网络服务；
4. 支持 HTTP、HTTPS、SOCKS；
5. 关闭时恢复原状态，而不是简单全部清空；
6. 异常退出时下次启动提示恢复；
7. 不默认开启。

第一阶段可以完全不做，以降低权限和恢复风险。

---

## 10. 凭证转换模块

## 10.1 实现原则

参考 `semyin/cvt` 对外公开的格式说明，但：

- 不复制其 `index.html`；
- 不复制其 JavaScript、CSS 和界面；
- 不嵌入在线地址；
- 独立编写解析、映射、校验和导出逻辑；
- 保留一份格式兼容测试样本。

## 10.2 安全规则

- 不发送任何网络请求；
- 不写数据库；
- 不写普通日志；
- 不写“最近文件”；
- 不自动复制剪贴板；
- 不读取 `~/.cli-proxy-api`，除非用户主动选择；
- 页面卸载时清空状态；
- Token 预览默认显示：
  ```text
  sk-abc...xyz
  ```
- 崩溃报告中禁止包含输入内容；
- 导出只写入用户明确选择的路径。

## 10.3 输入类型

支持：

- 单个 CPA auth JSON；
- CPA auth JSON 数组；
- NDJSON；
- 连续多个 JSON；
- 多个 `.json` 文件；
- sub2api DataPayload；
- `{ "data": { ... } }` 包装结构；
- `accounts` 数组；
- 单个 account。

## 10.4 输出

### CPA → sub2api

```json
{
  "type": "sub2api-data",
  "version": 1,
  "exported_at": "ISO-8601",
  "proxies": [],
  "accounts": []
}
```

### sub2api → CPA

- 每个账号生成一份 auth JSON；
- 文件名必须经过安全清洗；
- 统一打包 ZIP；
- 禁止在文件名中使用 Token 或完整邮箱之外的敏感字段。

## 10.5 解析器架构

```text
Raw Input
   │
   ▼
Input Detector
   │
   ├── JSON
   ├── JSON Array
   ├── NDJSON
   └── Concatenated JSON
   │
   ▼
Normalized Credential Model
   │
   ├── CPA Exporter
   └── sub2api Exporter
```

统一模型示例：

```rust
struct NormalizedCredential {
    source: CredentialSource,
    provider: String,
    account_id: Option<String>,
    email: Option<String>,
    access_token: Option<SecretString>,
    refresh_token: Option<SecretString>,
    id_token: Option<SecretString>,
    expires_at: Option<DateTime<Utc>>,
    disabled: bool,
    extra: serde_json::Map<String, Value>,
}
```

敏感字符串应使用不会自动 Debug 输出明文的包装类型。

---

## 11. CC Switch 兼容管理模块

## 11.1 采用方式

不采用：

```text
完整 CC Switch 二进制作为 sidecar
完整 CC Switch 页面嵌套
整仓 Fork 后每版强行合并
```

采用：

```text
独立实现 CLI 配置管理模块
        │
        ├── 参考公开配置行为
        ├── 选择性复用 MIT 代码
        ├── 保留版权声明
        └── 通过测试保证兼容
```

## 11.2 第一阶段功能

### Provider

支持：

- 官方直连；
- 本地 CLIProxyAPI；
- 用户自定义 OpenAI 兼容服务；
- 用户自定义 Anthropic 兼容服务；
- Gemini 兼容服务。

默认不内置商业中转站预设。

### CLIProxyAPI 本地预设

```text
名称：本地 CLIProxyAPI
Base URL：http://127.0.0.1:8317/v1
API Key：引用本地安全存储
```

用户点击应用时，才修改对应 CLI 配置。

### 配置保护

必须遵守：

- 不删除未知字段；
- 不覆盖官方 OAuth 文件；
- 只更新自己负责的字段；
- 写入前自动备份；
- 使用原子替换；
- 写入后重新解析验证；
- 验证失败立即恢复。

## 11.3 原子写入

标准流程：

```text
读取原文件
   │
   ▼
解析 + 保留未知字段
   │
   ▼
生成新内容
   │
   ▼
写临时文件
   │
   ▼
fsync
   │
   ▼
重新解析验证
   │
   ▼
rename 原子替换
```

备份命名：

```text
config.toml.20260714-213015.backup
```

备份保留策略：

- 默认每个文件保留 10 份；
- 用户可手动固定某个备份；
- 不自动备份 OAuth Token 内容到应用数据库；
- 备份目录权限限制为当前用户。

## 11.4 MCP 管理

统一数据库模型：

```text
mcp_servers
├── id
├── name
├── transport
├── command
├── args_json
├── env_json
├── url
├── enabled_codex
├── enabled_claude
├── enabled_gemini
├── created_at
└── updated_at
```

同步原则：

- 数据库是管理视图，不是唯一真相；
- 首次读取时导入现有配置；
- 写入时保留外部未知 MCP；
- 遇到冲突时显示差异，不静默覆盖。

## 11.5 Skills 管理

支持：

- 本地目录导入；
- ZIP 导入；
- Git 仓库导入放到第二阶段；
- 启用/禁用；
- 复制或符号链接模式；
- 卸载前备份；
- 文件哈希检测外部修改。

## 11.6 CC Switch 上游更新

只监控以下变化：

```text
Codex 配置格式
Claude Code 配置格式
Gemini CLI 配置格式
MCP 同步
Skills 同步
原子写入
备份恢复
数据库迁移思路
```

忽略：

```text
商业 Provider 预设
赞助和合作商
本地反向代理
使用计费面板
云同步
CC Switch Updater
广告素材
推广 README
```

自动化流程：

```mermaid
flowchart LR
    A[定时检查 CC Switch Release] --> B[生成差异报告]
    B --> C[按路径和关键词分类]
    C --> D[Codex 分析候选变更]
    D --> E[创建 GitHub Issue/PR 草稿]
    E --> F[人工审查]
    F --> G[运行兼容测试]
    G --> H[随客户端版本发布]
```

禁止自动合并上游源码并自动发布。

---

## 12. 数据库设计

建议 SQLite，启用 WAL。

## 12.1 主要表

```sql
CREATE TABLE app_settings (
  key TEXT PRIMARY KEY,
  value_json TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE providers (
  id TEXT PRIMARY KEY,
  app_type TEXT NOT NULL,
  name TEXT NOT NULL,
  provider_type TEXT NOT NULL,
  base_url TEXT,
  api_key_ref TEXT,
  config_json TEXT NOT NULL,
  is_builtin INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE component_versions (
  component TEXT PRIMARY KEY,
  current_version TEXT NOT NULL,
  bundled_version TEXT,
  backup_version TEXT,
  installed_path TEXT,
  sha256 TEXT,
  updated_at TEXT NOT NULL
);

CREATE TABLE subscriptions (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  secret_ref TEXT NOT NULL,
  local_path TEXT,
  enabled INTEGER NOT NULL DEFAULT 1,
  last_updated_at TEXT,
  last_error TEXT
);

CREATE TABLE mcp_servers (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  config_json TEXT NOT NULL,
  enabled_codex INTEGER NOT NULL DEFAULT 0,
  enabled_claude INTEGER NOT NULL DEFAULT 0,
  enabled_gemini INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE skills (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  source_type TEXT NOT NULL,
  source_ref TEXT,
  local_path TEXT NOT NULL,
  hash TEXT,
  enabled_codex INTEGER NOT NULL DEFAULT 0,
  enabled_claude INTEGER NOT NULL DEFAULT 0,
  enabled_gemini INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE update_history (
  id TEXT PRIMARY KEY,
  component TEXT NOT NULL,
  from_version TEXT,
  to_version TEXT NOT NULL,
  status TEXT NOT NULL,
  message TEXT,
  created_at TEXT NOT NULL
);
```

## 12.2 不进入 SQLite 的内容

- OAuth Token；
- CLIProxyAPI auth JSON；
- 完整 API Key；
- 完整订阅 URL；
- Mihomo Controller Secret；
- Management Secret；
- 自定义代理密码；
- CVT 输入和输出内容。

这些应保留在原始文件或 macOS Keychain。

---

## 13. Secret 管理

macOS Keychain 项目名建议：

```text
com.example.ai-cli-desktop
```

Key 类型：

```text
cliproxy.management-secret
cliproxy.api-key
mihomo.controller-secret
subscription.<uuid>.url
provider.<uuid>.api-key
proxy.<uuid>.password
```

规则：

- 前端拿不到完整 Secret；
- Rust command 只返回脱敏值；
- 复制 API Key 需要用户主动点击；
- 复制后可提示 30 秒后清空剪贴板，但不要强制；
- 日志统一经过 Secret Redactor；
- Panic 和错误栈不得包含请求头。

---

## 14. 权限与安全模型

## 14.1 Tauri Capability

主窗口只授予必要权限。

凭证转换窗口建议独立 capability：

```json
{
  "identifier": "credential-converter",
  "windows": ["credential-converter"],
  "permissions": [
    "core:default",
    "dialog:allow-open",
    "dialog:allow-save"
  ]
}
```

不要授予：

```text
shell:allow-execute
shell:allow-spawn
http 任意访问
fs 全目录读写
```

## 14.2 Sidecar 权限

只允许：

```text
cli-proxy-api
mihomo
```

不允许前端传入任意命令名。

Sidecar 参数由 Rust 构造，不接受原始 Shell 字符串。

## 14.3 本地接口

| 服务 | 监听地址 | 默认 |
|---|---|---|
| CLIProxyAPI | `127.0.0.1:8317` | 开 |
| Mihomo Mixed Port | `127.0.0.1:7890` | 关 |
| Mihomo Controller | `127.0.0.1:9090` | 关 |
| CLIProxy Management | localhost + secret | 开 |

禁止默认监听 `0.0.0.0`。

## 14.4 Content Security Policy

主前端默认：

```text
default-src 'self';
script-src 'self';
style-src 'self' 'unsafe-inline';
img-src 'self' data:;
connect-src 'self' http://127.0.0.1:8317 http://127.0.0.1:9090;
object-src 'none';
frame-src 'none';
base-uri 'self';
```

Management Center 使用独立 WebView 或由 CLIProxyAPI 本地服务承载，不与高权限主页面共享 capability。

## 14.5 日志脱敏

匹配并隐藏：

- `Authorization`；
- `Bearer`；
- `api_key`；
- `access_token`；
- `refresh_token`；
- `id_token`；
- URL 中的用户信息；
- Cookie；
- Mihomo 订阅地址。

日志级别：

```text
应用日志：默认 INFO
请求正文：永不记录
响应正文：永不记录
凭证转换：仅记录成功/失败数量
```

---

## 15. 更新系统

## 15.1 组件锁定文件

```json
{
  "generated_at": "2026-07-14T00:00:00Z",
  "components": {
    "cliproxyapi": {
      "repository": "router-for-me/CLIProxyAPI",
      "version": "人工锁定版本",
      "asset": "人工确认的 macOS arm64 资产名",
      "sha256": "构建时记录"
    },
    "management_center": {
      "repository": "router-for-me/Cli-Proxy-API-Management-Center",
      "version": "人工锁定版本",
      "asset": "management.html",
      "sha256": "构建时记录"
    },
    "mihomo": {
      "repository": "MetaCubeX/mihomo",
      "version": "人工锁定版本",
      "asset": "人工确认的 macOS arm64 资产名",
      "sha256": "构建时记录",
      "source_branch_note": "使用官方 Release/经验证分支，不依赖默认分支"
    }
  }
}
```

## 15.2 CLIProxyAPI 更新流程

```text
检查官方 Release
      │
      ▼
显示版本和更新说明
      │
用户确认
      │
      ▼
下载到 update-cache
      │
      ▼
校验仓库 / tag / 资产名 / 架构 / SHA256
      │
      ▼
解压并执行 --version
      │
      ▼
停止旧进程
      │
      ▼
旧版本重命名为 .backup
      │
      ▼
原子替换
      │
      ▼
启动新版本并健康检查
      │
      ├── 成功：记录版本
      └── 失败：自动回滚
```

## 15.3 Mihomo 更新流程

与 CLIProxyAPI 相同，但增加：

- 检查资产对应 macOS arm64；
- 检查二进制 `--version`；
- 检查 Controller API；
- 不从默认分支构建；
- 保留 GPLv3 许可证和源码获取链接；
- 更新后不自动启用代理。

## 15.4 Management Center 更新

- 下载 `management.html`；
- 检查 SHA-256；
- 禁止引用非预期远程脚本；
- 备份旧文件；
- 原子替换；
- 用本地 CLIProxyAPI 打开；
- 页面无法加载时回滚。

## 15.5 客户端更新

使用 Tauri Updater：

- 本项目 GitHub Releases；
- 更新包必须签名；
- 客户端内置公钥；
- 禁止关闭签名验证；
- 默认检查更新但不静默安装；
- 客户端更新与核心更新分开显示。

## 15.6 更新设置默认值

```text
启动时检查客户端更新             开
启动时检查 CLIProxyAPI 更新       开
启动时检查 Management Center 更新 开
启动时检查 Mihomo 更新            开
自动下载                          关
自动安装                          关
预发布版本                        关
```

---

## 16. 许可证策略

## 16.1 CLIProxyAPI

当前官方仓库显示 MIT License。

要求：

- 保留 LICENSE；
- 在 `THIRD_PARTY_LICENSES.md` 中记录版本、仓库和版权；
- 若修改源码，标明修改；
- 推荐只分发未修改官方二进制。

## 16.2 Management Center

构建时检查其当前 LICENSE，并随分发版本保留对应许可证。

## 16.3 CC Switch

当前仓库显示 MIT License。

如果复制或改写实质性代码：

- 保留原版权声明；
- 保留 MIT 文本；
- 标明哪些模块基于 CC Switch；
- 不冒充 CC Switch 官方版本；
- 不沿用其品牌和 Logo。

## 16.4 CVT

当前仓库页面未看到明确 LICENSE。

因此：

- 不复制源码；
- 不复制界面；
- 不直接内置其 HTML；
- 仅根据公开格式说明独立实现；
- 若未来作者添加明确许可证，可重新评估。

## 16.5 Mihomo

代理核心发布分支使用 GPLv3。

推荐分发方式：

- Mihomo 保持独立、未修改二进制；
- Tauri 仅通过进程和本地 HTTP API 交互；
- App 中提供 GPLv3 全文；
- 标注准确版本；
- 提供对应源码获取地址；
- 若修改 Mihomo，必须按 GPLv3 提供修改后的对应源码。

> 本节是工程合规建议，不替代正式法律意见。

---

## 17. UI 信息架构

## 17.1 左侧导航

```text
概览
API 代理
CLI 配置
MCP
Skills
凭证转换
网络代理
日志
设置
```

## 17.2 概览页

显示：

```text
CLIProxyAPI       运行中 / 已停止
本地地址           http://127.0.0.1:8317/v1
网络出口           直连
Mihomo            未运行
Codex Provider    本地 CLIProxyAPI
Claude Provider   官方直连
Gemini Provider   未配置
```

快捷按钮：

- 打开 Management Center；
- 复制 Base URL；
- 复制 API Key；
- 重启 CLIProxyAPI；
- 切换网络出口；
- 查看日志。

## 17.3 API 代理页

嵌入或打开官方 Management Center。

外围工具栏：

- 核心状态；
- 当前核心版本；
- 重启；
- 检查更新；
- 恢复上一版本；
- 打开配置目录；
- 打开日志目录。

## 17.4 网络代理页

```text
当前网络出口：直连

[直连] [内置 Mihomo] [自定义代理]

Mihomo 核心：已停止
系统代理：关闭

订阅
节点分组
延迟测试
日志
```

任何“启用代理”操作都必须由用户点击。

## 17.5 凭证转换页

```text
方向：
[CPA → sub2api] [sub2api → CPA]

输入：
[粘贴] [选择文件] [选择多个文件]

检测：
账号数量、有效数量、跳过数量、错误数量

预览：
邮箱脱敏、Provider、过期时间、禁用状态

输出：
[导出 JSON] [导出 ZIP]
```

## 17.6 CLI 配置页

每个 CLI 独立：

```text
Codex
├── 官方直连
├── 本地 CLIProxyAPI
└── 自定义 Provider

Claude Code
├── 官方直连
├── 本地 CLIProxyAPI
└── 自定义 Provider

Gemini CLI
├── 官方直连
├── 本地 CLIProxyAPI
└── 自定义 Provider
```

应用配置前显示 Diff。

---

## 18. 菜单栏设计

```text
AI CLI Desktop
├── 打开主窗口
├── CLIProxyAPI：运行中
│   ├── 启动
│   ├── 停止
│   └── 重启
├── 网络出口
│   ├── 直连 ✓
│   ├── 内置 Mihomo
│   └── 自定义代理
├── 打开 Management Center
├── 打开日志
├── 检查更新
└── 退出
```

关闭窗口：

- 隐藏到菜单栏；
- 不停止 CLIProxyAPI。

点击“退出”：

- 恢复客户端自己修改过的临时系统代理状态；
- 停止由客户端启动的 Mihomo；
- 停止由客户端启动的 CLIProxyAPI；
- 不杀死用户手动启动且不属于本客户端的进程。

---

## 19. 错误处理

统一错误结构：

```rust
struct AppError {
    code: String,
    message: String,
    user_action: Option<String>,
    details_id: Option<String>,
}
```

错误分类：

```text
PROCESS_START_FAILED
PORT_ALREADY_IN_USE
CONFIG_PARSE_FAILED
CONFIG_WRITE_FAILED
HEALTH_CHECK_TIMEOUT
UPDATE_DOWNLOAD_FAILED
UPDATE_VERIFY_FAILED
UPDATE_ROLLBACK_FAILED
KEYCHAIN_ACCESS_FAILED
CREDENTIAL_PARSE_FAILED
CLI_CONFIG_CONFLICT
MIHOMO_SUBSCRIPTION_FAILED
```

用户界面不显示 Rust Debug 栈。

详细日志通过 `details_id` 定位。

---

## 20. 测试方案

## 20.1 单元测试

- CLIProxyAPI YAML 生成；
- Mihomo YAML 生成；
- URL 校验；
- Secret 脱敏；
- CPA/sub2api 解析；
- JSON/NDJSON/连续 JSON；
- TOML/JSON/YAML 保留未知字段；
- 原子写入；
- 版本比较；
- 资产 allowlist；
- SHA-256 校验。

## 20.2 集成测试

- 启动 CLIProxyAPI；
- Management 页面加载；
- 端口冲突；
- 子进程意外退出；
- 更新成功；
- 更新失败回滚；
- Mihomo 启停；
- 直连与代理模式切换；
- Provider 应用和恢复；
- Keychain 读写。

## 20.3 配置回归样本

```text
tests/fixtures/
├── codex/
│   ├── official-login.toml
│   ├── custom-provider.toml
│   └── unknown-fields.toml
├── claude/
│   ├── official.json
│   ├── custom-provider.json
│   └── plugins-preserved.json
├── gemini/
├── cpa/
└── sub2api/
```

每次 CC Switch 兼容层更新必须运行：

- 读取；
- 切换；
- 回写；
- 未知字段保留；
- OAuth 文件不变；
- MCP 不丢；
- Skills 不丢；
- 失败恢复。

## 20.4 macOS 实机测试

至少覆盖：

- macOS 当前主版本；
- 前一个主版本；
- Apple Silicon；
- 无代理环境；
- 已开启其他代理客户端；
- 8317/7890/9090 被占用；
- GitHub 不可访问；
- Keychain 拒绝；
- App 被强制退出；
- 更新中断。

---

## 21. CI/CD

## 21.1 Pull Request

```text
pnpm install --frozen-lockfile
pnpm typecheck
pnpm test
cargo fmt --check
cargo clippy -- -D warnings
cargo test
构建 debug app
许可证扫描
Secret 扫描
```

## 21.2 Release

```text
1. 锁定组件版本
2. 下载官方资产
3. 校验 SHA-256
4. 生成 THIRD_PARTY_LICENSES
5. 构建 macOS arm64
6. 对主程序和所有 sidecar codesign
7. 启用 Hardened Runtime
8. Apple Notarization
9. Staple
10. 生成 Tauri updater 签名
11. 发布 GitHub Release
12. 生成 latest.json
```

## 21.3 上游监控

定时 Workflow：

- CLIProxyAPI 新 Release；
- Management Center 新 Release；
- Mihomo 新 Release；
- CC Switch 新 Release；
- 许可证变化；
- 资产名变化；
- 默认分支/Release 异常变化。

只创建 Issue，不自动升级生产版本。

---

## 22. 开发里程碑

## 阶段 0：工程初始化

预计 1～2 天。

- Tauri 2；
- React；
- Rust；
- 路由；
- 日志；
- SQLite；
- Keychain；
- 单实例；
- 基础 CI。

## 阶段 1：CLIProxyAPI MVP

预计 4～7 天。

- Sidecar；
- 默认配置；
- 启停；
- 健康检查；
- Management Center；
- 菜单栏；
- 日志；
- DMG。

验收：

- 新 Mac 安装后可登录账号；
- Codex 可以通过 localhost 调用；
- 关闭窗口不停止服务；
- 退出时正常停止。

## 阶段 2：核心更新和回滚

预计 3～5 天。

- CLIProxyAPI 更新；
- Management Center 更新；
- 校验；
- 备份；
- 回滚；
- 版本页面。

## 阶段 3：Mihomo 可选模块

预计 5～8 天。

- Sidecar；
- 配置；
- 订阅；
- 节点；
- 延迟；
- 手动出口切换；
- 更新回滚；
- 默认直连验证。

## 阶段 4：凭证转换

预计 2～4 天。

- 独立解析器；
- 文件导入；
- 多格式；
- ZIP；
- 脱敏；
- 安全测试。

## 阶段 5：CLI 配置管理

预计 7～14 天。

- Codex；
- Claude Code；
- Gemini；
- Provider；
- 本地 CLIProxyAPI 预设；
- Diff；
- 原子写入；
- 备份恢复；
- MCP；
- Skills。

## 阶段 6：发布质量

预计 4～8 天。

- 签名；
- 公证；
- Updater；
- 崩溃处理；
- 安全审计；
- 完整回归。

### 总体估算

个人使用 MVP：

```text
约 1～2 周
```

包含 Mihomo、转换器和基础 CLI 管理：

```text
约 3～5 周
```

达到可公开稳定发布：

```text
约 5～8 周
```

具体时间取决于 Codex 生成代码后的实机调试和上游格式兼容测试。

---

## 23. 第一版验收标准

### 功能

- [ ] App 能在 macOS Apple Silicon 启动；
- [ ] CLIProxyAPI 可一键启停；
- [ ] Management Center 本地可用；
- [ ] 多账号登录和轮询由官方面板完成；
- [ ] 默认网络出口是直连；
- [ ] Mihomo 默认不启动；
- [ ] 用户可主动让 CLIProxyAPI 使用 Mihomo；
- [ ] 切回直连后 `proxy-url` 被正确清除；
- [ ] 凭证转换全程离线；
- [ ] Codex/Claude/Gemini 配置写入有 Diff 和备份；
- [ ] 核心更新失败自动回滚。

### 安全

- [ ] 只监听 localhost；
- [ ] Management API 有 Secret；
- [ ] Controller 有 Secret；
- [ ] 日志不包含 Token；
- [ ] CVT 输入不落盘；
- [ ] 不包含广告、购买、赞助、返利；
- [ ] 不包含遥测；
- [ ] 不静默修改系统代理；
- [ ] 不静默更新执行文件。

### 合规

- [ ] CLIProxyAPI MIT 许可证已附带；
- [ ] CC Switch 被复用代码的 MIT 声明已附带；
- [ ] Mihomo GPLv3 已附带；
- [ ] Mihomo 对应源码地址已提供；
- [ ] CVT 未直接复制源码；
- [ ] 第三方组件版本和哈希可追溯。

---

## 24. 给 Codex 的实施规则

可将以下内容放进项目根目录 `AGENTS.md`：

```markdown
# Project Rules

1. 本项目是本地优先的 macOS Tauri 客户端。
2. 默认网络模式必须为直连。
3. 未经用户明确操作，不得启动 Mihomo、开启系统代理或写入 proxy-url。
4. 不修改 CLIProxyAPI 和 Mihomo 核心源码。
5. 不复制 semyin/cvt 源码；凭证转换必须独立实现。
6. 不整仓复制 CC Switch；只实现必要的配置兼容模块。
7. 不加入广告、赞助、购买、返利、套餐或合作商预设。
8. 不加入 Analytics、Telemetry 或云端同步。
9. 不在日志、数据库或错误信息中保存 API Key、Token、Cookie、订阅 URL。
10. 所有 CLI 配置修改必须先备份、再原子写入、最后重新解析验证。
11. 所有可执行文件更新必须校验来源、资产名、架构和 SHA-256。
12. 更新失败必须回滚；App 包内保底核心永远不能被运行时修改。
13. 前端不得获得任意 Shell 执行权限。
14. 所有本地服务默认只监听 127.0.0.1。
15. 任何功能完成后必须增加对应单元测试或集成测试。
```

---

## 25. 推荐开发顺序

不要让 Codex 一次完成整个项目，建议拆成以下 PR：

```text
PR-001 Tauri 工程与目录
PR-002 日志、SQLite、Keychain
PR-003 CLIProxyAPI Sidecar
PR-004 配置生成与健康检查
PR-005 Management Center
PR-006 菜单栏和进程生命周期
PR-007 CLIProxyAPI 更新/回滚
PR-008 Mihomo Sidecar
PR-009 Mihomo 订阅与节点
PR-010 网络出口切换
PR-011 凭证转换器
PR-012 Codex 配置管理
PR-013 Claude Code 配置管理
PR-014 Gemini 配置管理
PR-015 MCP
PR-016 Skills
PR-017 签名、公证和 Updater
PR-018 安全审计和发布
```

每个 PR 必须能够独立测试和回滚。

---

## 26. 最终架构结论

本项目应采用：

```text
自研 Tauri 2 主外壳
├── 官方 CLIProxyAPI Sidecar
├── 官方 Management Center 本地页面
├── 官方 Mihomo Sidecar（可选、默认关闭）
├── 自研离线 CPA/sub2api 转换器
└── 自研 CLI 配置兼容管理层
    └── 选择性参考 CC Switch 的 MIT 实现
```

关键取舍：

1. **不把完整 CC Switch 塞进应用**，避免更新冲突和重复代理。
2. **不把 CVT 在线页面嵌入客户端**，避免敏感凭证被未来远程代码读取。
3. **不强制使用 Mihomo**，默认保持用户直连习惯。
4. **CLIProxyAPI、面板和 Mihomo独立更新**，不用每次重发整个客户端。
5. **所有第三方核心都锁定版本、校验资产并支持回滚**。
6. **客户端本身只做本地管理，不成为账号、套餐或代理服务平台**。

---

## 27. 官方参考资料

### CLIProxyAPI

- 仓库：<https://github.com/router-for-me/CLIProxyAPI>
- 配置示例：<https://github.com/router-for-me/CLIProxyAPI/blob/main/config.example.yaml>
- Releases：<https://github.com/router-for-me/CLIProxyAPI/releases>
- 官方说明：<https://help.router-for.me/>

### Management Center

- 仓库：<https://github.com/router-for-me/Cli-Proxy-API-Management-Center>
- Releases：<https://github.com/router-for-me/Cli-Proxy-API-Management-Center/releases>

### CC Switch

- 仓库：<https://github.com/farion1231/cc-switch>
- License：<https://github.com/farion1231/cc-switch/blob/main/LICENSE>
- Releases：<https://github.com/farion1231/cc-switch/releases>

### CVT

- 仓库：<https://github.com/semyin/cvt>

### Mihomo

- 仓库：<https://github.com/MetaCubeX/mihomo>
- Releases：<https://github.com/MetaCubeX/mihomo/releases>
- GPLv3（代理核心分支）：<https://github.com/MetaCubeX/mihomo/blob/Meta/LICENSE>

### Tauri 2

- Sidecar：<https://v2.tauri.app/develop/sidecar/>
- Updater：<https://v2.tauri.app/plugin/updater/>
- Capabilities：<https://v2.tauri.app/security/capabilities/>
- Shell：<https://v2.tauri.app/plugin/shell/>
- File System：<https://v2.tauri.app/plugin/file-system/>

---

## 28. 调研时点说明

本方案基于 2026-07-14 可见的公开仓库和官方文档编写。上游项目更新频繁，因此正式开工前应再次确认：

- 当前 Release Tag；
- macOS arm64 资产名称；
- SHA-256 或官方校验文件；
- LICENSE 是否变化；
- CLIProxyAPI 配置字段是否变化；
- Management API 是否变化；
- Codex、Claude Code、Gemini CLI 配置格式是否变化；
- Mihomo 官方发布分支和资产规则是否变化。

禁止把文档中的示例版本号当作永久固定值。生产构建必须使用 `components.lock.json` 记录实际构建版本和哈希。
