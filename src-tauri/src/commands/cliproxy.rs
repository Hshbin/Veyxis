use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::net::{Ipv4Addr, SocketAddrV4, TcpStream};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use reqwest::blocking::Client;
use serde::Serialize;
use serde_yaml::Value;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;
use uuid::Uuid;

use crate::cliproxy::{
    CliProxyConfig, CliProxyManager, CliProxyPaths, HealthCheckConfig, ManagerError,
    ProcessFailure, ProcessLogStream, ProcessState,
};
use crate::storage::keychain;
use crate::tray::{AppTray, CliProxyTrayStatus};

const API_KEY_ITEM: &str = "cliproxy.api-key";
const MANAGEMENT_SECRET_ITEM: &str = "cliproxy.management-secret";
const API_BASE_URL: &str = "http://127.0.0.1:8317/v1";
const MANAGEMENT_URL: &str = "http://127.0.0.1:8317/management.html";

#[derive(Clone)]
pub struct CliProxyService {
    manager: Arc<Mutex<CliProxyManager>>,
    operation: Arc<Mutex<()>>,
    paths: CliProxyPaths,
    http: Client,
    version: Option<String>,
    last_error: Arc<Mutex<Option<CliProxyErrorPayload>>>,
}

impl CliProxyService {
    pub fn new(paths: CliProxyPaths, version: Option<String>) -> Result<Self, CommandError> {
        let http = Client::builder()
            .connect_timeout(Duration::from_secs(1))
            .timeout(Duration::from_secs(2))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| {
                CommandError::new(
                    "HTTP_CLIENT_INITIALIZATION_FAILED",
                    "无法初始化本地健康检查客户端",
                    None,
                )
            })?;

        Ok(Self {
            manager: Arc::new(Mutex::new(CliProxyManager::new(paths.clone()))),
            operation: Arc::new(Mutex::new(())),
            paths,
            http,
            version,
            last_error: Arc::new(Mutex::new(None)),
        })
    }

    fn manager(&self) -> Result<MutexGuard<'_, CliProxyManager>, CommandError> {
        self.manager.lock().map_err(|_| {
            CommandError::new(
                "PROCESS_STATE_UNAVAILABLE",
                "CLIProxyAPI 进程状态暂时不可用",
                Some("退出并重新打开 Veyxis"),
            )
        })
    }

    fn operation(&self) -> Result<MutexGuard<'_, ()>, CommandError> {
        self.operation.lock().map_err(|_| {
            CommandError::new(
                "PROCESS_OPERATION_UNAVAILABLE",
                "CLIProxyAPI 操作锁暂时不可用",
                Some("退出并重新打开 Veyxis"),
            )
        })
    }

    fn set_last_error(&self, error: &CommandError) {
        if let Ok(mut last_error) = self.last_error.lock() {
            *last_error = Some(error.as_payload());
        }
    }

    fn clear_last_error(&self) {
        if let Ok(mut last_error) = self.last_error.lock() {
            *last_error = None;
        }
    }

    pub(crate) fn status(&self) -> Result<CliProxyStatus, CommandError> {
        let snapshot = self.manager()?.snapshot();
        let state = lifecycle_name(snapshot.state());
        let recent_logs = snapshot
            .recent_logs()
            .iter()
            .map(|line| CliProxyLogEntry {
                timestamp: status_timestamp(),
                level: match line.stream() {
                    ProcessLogStream::Stdout => "info",
                    ProcessLogStream::Stderr => "error",
                },
                message: line.text().to_owned(),
            })
            .collect();
        let last_error = snapshot
            .last_failure()
            .map(process_failure_payload)
            .or_else(|| {
                self.last_error
                    .lock()
                    .ok()
                    .and_then(|last_error| last_error.clone())
            });

        Ok(CliProxyStatus {
            state,
            version: self.version.clone(),
            base_url: API_BASE_URL,
            management_available: snapshot.state() == ProcessState::Running,
            recent_logs,
            last_error,
        })
    }

    fn ensure_configuration(&self) -> Result<String, CommandError> {
        if self.paths.config().is_file() {
            let api_key = keychain::get_secret(API_KEY_ITEM).map_err(|_| {
                CommandError::new(
                    "KEYCHAIN_ACCESS_FAILED",
                    "无法读取 CLIProxyAPI 本地密钥",
                    Some("允许 Veyxis 访问 macOS 钥匙串后重试"),
                )
            })?;
            let management_secret = keychain::get_secret(MANAGEMENT_SECRET_ITEM).map_err(|_| {
                CommandError::new(
                    "KEYCHAIN_ACCESS_FAILED",
                    "无法读取 Management Center 管理密钥",
                    Some("允许 Veyxis 访问 macOS 钥匙串后重试"),
                )
            })?;
            let contents = fs::read_to_string(self.paths.config()).map_err(|_| {
                CommandError::new(
                    "CONFIG_PARSE_FAILED",
                    "无法读取现有 CLIProxyAPI 配置",
                    Some("检查 ~/.cli-proxy-api/config.yaml 权限"),
                )
            })?;
            validate_config_contents(&contents, &api_key, &management_secret)?;
            return Ok(api_key);
        }

        let api_key = random_secret("vxs_api");
        let management_secret = random_secret("vxs_management");
        let config =
            CliProxyConfig::new(api_key.clone(), management_secret.clone()).map_err(|_| {
                CommandError::new(
                    "CONFIG_GENERATION_FAILED",
                    "无法生成 CLIProxyAPI 安全默认配置",
                    None,
                )
            })?;
        let yaml = config.to_yaml();
        validate_config_contents(&yaml, &api_key, &management_secret)?;

        keychain::set_secret(API_KEY_ITEM, &api_key).map_err(|_| keychain_write_error())?;
        if keychain::set_secret(MANAGEMENT_SECRET_ITEM, &management_secret).is_err() {
            let _ = keychain::delete_secret(API_KEY_ITEM);
            return Err(keychain_write_error());
        }
        if write_initial_config(self.paths.config(), &yaml).is_err() {
            let _ = keychain::delete_secret(API_KEY_ITEM);
            let _ = keychain::delete_secret(MANAGEMENT_SECRET_ITEM);
            return Err(CommandError::new(
                "CONFIG_WRITE_FAILED",
                "无法写入 CLIProxyAPI 初始配置",
                Some("检查 ~/.cli-proxy-api 目录权限"),
            ));
        }

        Ok(api_key)
    }

    pub(crate) fn start(&self) -> Result<(), CommandError> {
        let _operation = self.operation()?;
        self.start_locked()
    }

    fn start_locked(&self) -> Result<(), CommandError> {
        let api_key = self.ensure_configuration()?;
        {
            let mut manager = self.manager()?;
            manager.start().map_err(manager_error)?;
        }

        let health = HealthCheckConfig::for_local_api(api_key).map_err(|_| {
            CommandError::new(
                "HEALTH_CHECK_CONFIGURATION_FAILED",
                "本地健康检查配置无效",
                None,
            )
        })?;
        if let Err(error) = self.wait_until_healthy(&health) {
            if let Ok(mut manager) = self.manager() {
                let _ = manager.stop();
            }
            return Err(error);
        }

        self.manager()?.mark_healthy().map_err(manager_error)?;
        self.clear_last_error();
        Ok(())
    }

    fn wait_until_healthy(&self, health: &HealthCheckConfig) -> Result<(), CommandError> {
        let deadline = std::time::Instant::now() + health.timeout();
        while std::time::Instant::now() < deadline {
            let state = self.manager()?.snapshot().state();
            if let ProcessState::Failed(failure) = state {
                return Err(process_failure_error(failure));
            }
            if !matches!(state, ProcessState::Starting | ProcessState::Running) {
                return Err(CommandError::new(
                    "PROCESS_START_FAILED",
                    "CLIProxyAPI 在健康检查完成前停止",
                    Some("查看最近日志后重试"),
                ));
            }

            if self.health_passes(health) {
                return Ok(());
            }
            thread::sleep(health.poll_interval());
        }

        Err(CommandError::new(
            "HEALTH_CHECK_TIMEOUT",
            "CLIProxyAPI 启动后未能及时通过本地健康检查",
            Some("检查端口占用和最近日志后重试"),
        ))
    }

    fn health_passes(&self, health: &HealthCheckConfig) -> bool {
        let address = SocketAddrV4::new(Ipv4Addr::LOCALHOST, health.port());
        if TcpStream::connect_timeout(&address.into(), Duration::from_millis(500)).is_err() {
            return false;
        }

        let management_ok = self
            .http
            .get(format!(
                "{}{path}",
                health.base_url(),
                path = "/management.html"
            ))
            .send()
            .is_ok_and(|response| response.status().is_success());
        if !management_ok {
            return false;
        }

        self.http
            .get(format!("{}{path}", health.base_url(), path = "/v1/models"))
            .bearer_auth(health.api_key())
            .send()
            .ok()
            .filter(|response| response.status().is_success())
            .and_then(|response| response.text().ok())
            .and_then(|body| serde_json::from_str::<serde_json::Value>(&body).ok())
            .is_some_and(|body| body.is_object() || body.is_array())
    }

    pub(crate) fn stop(&self) -> Result<(), CommandError> {
        let _operation = self.operation()?;
        self.stop_locked()
    }

    fn stop_locked(&self) -> Result<(), CommandError> {
        self.manager()?.stop().map_err(manager_error)?;
        self.clear_last_error();
        Ok(())
    }

    pub(crate) fn restart(&self) -> Result<(), CommandError> {
        let _operation = self.operation()?;
        self.stop_locked()?;
        self.start_locked()
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CliProxyStatus {
    state: &'static str,
    version: Option<String>,
    base_url: &'static str,
    management_available: bool,
    recent_logs: Vec<CliProxyLogEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_error: Option<CliProxyErrorPayload>,
}

#[derive(Clone, Serialize)]
pub struct CliProxyLogEntry {
    timestamp: String,
    level: &'static str,
    message: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CliProxyErrorPayload {
    code: String,
    message: String,
    user_action: Option<String>,
    details_id: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    code: String,
    message: String,
    user_action: Option<String>,
    details_id: Option<String>,
}

impl CommandError {
    fn new(code: &str, message: &str, user_action: Option<&str>) -> Self {
        Self {
            code: code.to_owned(),
            message: message.to_owned(),
            user_action: user_action.map(str::to_owned),
            details_id: Some(Uuid::new_v4().to_string()),
        }
    }

    fn as_payload(&self) -> CliProxyErrorPayload {
        CliProxyErrorPayload {
            code: self.code.clone(),
            message: self.message.clone(),
            user_action: self.user_action.clone(),
            details_id: self.details_id.clone(),
        }
    }
}

impl std::fmt::Debug for CommandError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CommandError")
            .field("code", &self.code)
            .field("message", &self.message)
            .field("user_action", &self.user_action)
            .field("details_id", &self.details_id)
            .finish()
    }
}

impl std::fmt::Display for CommandError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for CommandError {}

#[tauri::command]
pub fn get_cliproxy_status(
    service: State<'_, CliProxyService>,
) -> Result<CliProxyStatus, CommandError> {
    service.status().inspect_err(|error| {
        service.set_last_error(error);
    })
}

#[tauri::command]
pub async fn start_cliproxy(
    app: AppHandle,
    service: State<'_, CliProxyService>,
) -> Result<(), CommandError> {
    set_app_tray_status(&app, CliProxyTrayStatus::Starting);
    let service = service.inner().clone();
    let worker = service.clone();
    let result = tauri::async_runtime::spawn_blocking(move || worker.start())
        .await
        .map_err(|_| background_operation_error())
        .and_then(|result| result);
    finish_process_action(&app, &service, result, CliProxyTrayStatus::Running)
}

#[tauri::command]
pub async fn stop_cliproxy(
    app: AppHandle,
    service: State<'_, CliProxyService>,
) -> Result<(), CommandError> {
    set_app_tray_status(&app, CliProxyTrayStatus::Stopping);
    let service = service.inner().clone();
    let worker = service.clone();
    let result = tauri::async_runtime::spawn_blocking(move || worker.stop())
        .await
        .map_err(|_| background_operation_error())
        .and_then(|result| result);
    finish_process_action(&app, &service, result, CliProxyTrayStatus::Stopped)
}

#[tauri::command]
pub async fn restart_cliproxy(
    app: AppHandle,
    service: State<'_, CliProxyService>,
) -> Result<(), CommandError> {
    set_app_tray_status(&app, CliProxyTrayStatus::Starting);
    let service = service.inner().clone();
    let worker = service.clone();
    let result = tauri::async_runtime::spawn_blocking(move || worker.restart())
        .await
        .map_err(|_| background_operation_error())
        .and_then(|result| result);
    finish_process_action(&app, &service, result, CliProxyTrayStatus::Running)
}

#[tauri::command]
pub fn open_cliproxy_management(
    app: AppHandle,
    service: State<'_, CliProxyService>,
) -> Result<(), CommandError> {
    let status = service.status().inspect_err(|error| {
        service.set_last_error(error);
    })?;
    let result = if status.management_available {
        app.opener()
            .open_url(MANAGEMENT_URL, None::<&str>)
            .map_err(|_| {
                CommandError::new(
                    "MANAGEMENT_OPEN_FAILED",
                    "无法打开本地 Management Center",
                    Some("确认 CLIProxyAPI 正在运行后重试"),
                )
            })
    } else {
        Err(CommandError::new(
            "MANAGEMENT_UNAVAILABLE",
            "Management Center 尚未就绪",
            Some("先启动 CLIProxyAPI 并等待健康检查通过"),
        ))
    };
    match result {
        Ok(()) => {
            service.clear_last_error();
            Ok(())
        }
        Err(error) => {
            service.set_last_error(&error);
            Err(error)
        }
    }
}

fn lifecycle_name(state: ProcessState) -> &'static str {
    match state {
        ProcessState::Stopped => "stopped",
        ProcessState::Starting => "starting",
        ProcessState::Running => "running",
        ProcessState::Stopping => "stopping",
        ProcessState::Failed(_) => "failed",
    }
}

fn finish_process_action(
    app: &AppHandle,
    service: &CliProxyService,
    result: Result<(), CommandError>,
    success_status: CliProxyTrayStatus,
) -> Result<(), CommandError> {
    match result {
        Ok(()) => {
            service.clear_last_error();
            set_app_tray_status(app, success_status);
            Ok(())
        }
        Err(error) => {
            service.set_last_error(&error);
            set_app_tray_status(app, CliProxyTrayStatus::Failed);
            Err(error)
        }
    }
}

fn set_app_tray_status(app: &AppHandle, status: CliProxyTrayStatus) {
    if let Some(tray) = app.try_state::<AppTray<tauri::Wry>>() {
        let _ = tray.set_status(status);
    }
}

fn background_operation_error() -> CommandError {
    CommandError::new(
        "PROCESS_OPERATION_FAILED",
        "CLIProxyAPI 后台操作未能完成",
        Some("查看最近日志后重试"),
    )
}

fn manager_error(error: ManagerError) -> CommandError {
    let (message, action) = match error {
        ManagerError::AlreadyRunning => ("CLIProxyAPI 已经在运行或正在启动", None),
        ManagerError::ExecutableMissing => (
            "未找到 CLIProxyAPI 可执行文件",
            Some("重新安装 Veyxis 或恢复内置核心"),
        ),
        ManagerError::ExecutableNotRunnable => (
            "CLIProxyAPI 可执行文件权限无效",
            Some("重新安装 Veyxis 或修复核心执行权限"),
        ),
        ManagerError::ConfigMissing => (
            "未找到 CLIProxyAPI 配置文件",
            Some("重新启动以生成安全默认配置"),
        ),
        ManagerError::PanelMissing => (
            "未找到本地 Management Center",
            Some("重新安装 Veyxis 或恢复面板资源"),
        ),
        ManagerError::PortAlreadyInUse => (
            "本地端口 8317 已被其他进程占用",
            Some("停止占用该端口的程序后重试"),
        ),
        ManagerError::PortCheckFailed => ("无法检查本地端口 8317", Some("检查本机网络权限后重试")),
        ManagerError::StartFailed => ("CLIProxyAPI 进程启动失败", Some("查看最近日志后重试")),
        ManagerError::StopFailed => (
            "CLIProxyAPI 进程未能正常停止",
            Some("退出 Veyxis 后检查残留进程"),
        ),
    };
    CommandError::new(error.error_code(), message, action)
}

fn process_failure_error(failure: ProcessFailure) -> CommandError {
    let payload = process_failure_payload(failure);
    CommandError {
        code: payload.code,
        message: payload.message,
        user_action: payload.user_action,
        details_id: payload.details_id,
    }
}

fn process_failure_payload(failure: ProcessFailure) -> CliProxyErrorPayload {
    let (message, action) = match failure {
        ProcessFailure::StartFailed => ("CLIProxyAPI 进程启动失败", "查看最近日志后重试"),
        ProcessFailure::PortAlreadyInUse => ("本地端口 8317 已被占用", "停止端口占用程序后重试"),
        ProcessFailure::ConfigInvalid => ("CLIProxyAPI 配置无效", "检查配置文件后重试"),
        ProcessFailure::HealthCheckTimeout => ("CLIProxyAPI 健康检查超时", "查看最近日志后重试"),
        ProcessFailure::UnexpectedExit => ("CLIProxyAPI 进程意外退出", "查看最近日志后重新启动"),
    };
    CliProxyErrorPayload {
        code: failure.error_code().to_owned(),
        message: message.to_owned(),
        user_action: Some(action.to_owned()),
        details_id: Some(Uuid::new_v4().to_string()),
    }
}

fn keychain_write_error() -> CommandError {
    CommandError::new(
        "KEYCHAIN_ACCESS_FAILED",
        "无法安全保存 CLIProxyAPI 本地密钥",
        Some("允许 Veyxis 访问 macOS 钥匙串后重试"),
    )
}

fn random_secret(prefix: &str) -> String {
    format!(
        "{prefix}_{}{}",
        Uuid::new_v4().simple(),
        Uuid::new_v4().simple()
    )
}

fn validate_config_contents(
    contents: &str,
    api_key: &str,
    management_secret: &str,
) -> Result<(), CommandError> {
    let document: Value = serde_yaml::from_str(contents).map_err(|_| unsafe_config_error())?;
    let root = document.as_mapping().ok_or_else(unsafe_config_error)?;
    let remote = yaml_value(root, "remote-management")
        .and_then(Value::as_mapping)
        .ok_or_else(unsafe_config_error)?;

    let local_host = yaml_value(root, "host").and_then(Value::as_str) == Some("127.0.0.1");
    let local_port = yaml_value(root, "port").and_then(Value::as_u64) == Some(8317);
    let remote_disabled =
        yaml_value(remote, "allow-remote").and_then(Value::as_bool) == Some(false);
    let panel_update_disabled =
        yaml_value(remote, "disable-auto-update-panel").and_then(Value::as_bool) == Some(true);
    let management_matches =
        yaml_value(remote, "secret-key").and_then(Value::as_str) == Some(management_secret);
    let api_key_matches = yaml_value(root, "api-keys")
        .and_then(Value::as_sequence)
        .is_some_and(|keys| keys.iter().any(|value| value.as_str() == Some(api_key)));
    let direct_network = yaml_value(root, "proxy-url")
        .is_none_or(|value| value.is_null() || value.as_str().is_some_and(str::is_empty));

    if local_host
        && local_port
        && remote_disabled
        && panel_update_disabled
        && management_matches
        && api_key_matches
        && direct_network
    {
        Ok(())
    } else {
        Err(unsafe_config_error())
    }
}

fn yaml_value<'a>(mapping: &'a serde_yaml::Mapping, key: &str) -> Option<&'a Value> {
    mapping.get(Value::String(key.to_owned()))
}

fn unsafe_config_error() -> CommandError {
    CommandError::new(
        "CONFIG_PARSE_FAILED",
        "现有 CLIProxyAPI 配置不符合本地安全要求，已拒绝启动",
        Some("确认仅监听 127.0.0.1、关闭远程管理并移除 proxy-url 后重试"),
    )
}

fn write_initial_config(path: &Path, contents: &str) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "config has no parent"))?;
    fs::create_dir_all(parent)?;
    let temporary = parent.join(format!(".config.yaml.{}.tmp", Uuid::new_v4().simple()));
    let result = (|| {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temporary)?;
        file.write_all(contents.as_bytes())?;
        file.sync_all()?;
        fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

fn status_timestamp() -> String {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    rfc3339_timestamp(elapsed.as_secs(), elapsed.subsec_millis())
}

fn rfc3339_timestamp(seconds: u64, milliseconds: u32) -> String {
    let days = (seconds / 86_400) as i64;
    let seconds_of_day = seconds % 86_400;
    let hour = seconds_of_day / 3_600;
    let minute = (seconds_of_day % 3_600) / 60;
    let second = seconds_of_day % 60;

    // Proleptic Gregorian conversion from days since the Unix epoch.
    let shifted = days + 719_468;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - 146_096
    } / 146_097;
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    year += if month <= 2 { 1 } else { 0 };

    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{milliseconds:03}Z")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_names_match_frontend_contract() {
        assert_eq!(lifecycle_name(ProcessState::Stopped), "stopped");
        assert_eq!(lifecycle_name(ProcessState::Starting), "starting");
        assert_eq!(lifecycle_name(ProcessState::Running), "running");
        assert_eq!(lifecycle_name(ProcessState::Stopping), "stopping");
        assert_eq!(
            lifecycle_name(ProcessState::Failed(ProcessFailure::StartFailed)),
            "failed"
        );
    }

    #[test]
    fn status_serializes_with_frontend_camel_case_fields() {
        let status = CliProxyStatus {
            state: "running",
            version: Some("1.0.0".to_owned()),
            base_url: API_BASE_URL,
            management_available: true,
            recent_logs: Vec::new(),
            last_error: None,
        };
        let value = serde_json::to_value(status).unwrap();
        assert_eq!(value["state"], "running");
        assert_eq!(value["baseUrl"], API_BASE_URL);
        assert_eq!(value["managementAvailable"], true);
        assert!(value.get("recentLogs").is_some());
        assert!(value.get("lastError").is_none());
    }

    #[test]
    fn generated_secrets_are_distinct_and_header_safe() {
        let first = random_secret("vxs_api");
        let second = random_secret("vxs_api");
        assert_ne!(first, second);
        assert!(first.starts_with("vxs_api_"));
        assert!(!first.contains('\r'));
        assert!(!first.contains('\n'));
        assert!(!first.contains(' '));
        assert!(first.len() >= 72);
    }

    #[test]
    fn formats_log_timestamps_as_utc_rfc3339() {
        assert_eq!(rfc3339_timestamp(0, 0), "1970-01-01T00:00:00.000Z");
        assert_eq!(
            rfc3339_timestamp(1_720_953_045, 123),
            "2024-07-14T10:30:45.123Z"
        );
    }

    #[test]
    fn initial_config_write_is_atomic_and_private() {
        let directory =
            std::env::temp_dir().join(format!("veyxis-command-test-{}", Uuid::new_v4()));
        let path = directory.join(".cli-proxy-api").join("config.yaml");
        write_initial_config(&path, "host: \"127.0.0.1\"\n").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "host: \"127.0.0.1\"\n");
        assert_eq!(
            fs::read_dir(path.parent().unwrap()).unwrap().count(),
            1,
            "temporary file was not cleaned up"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn existing_config_must_preserve_local_security_invariants() {
        let config = CliProxyConfig::new("local-key", "management-secret").unwrap();
        assert!(
            validate_config_contents(&config.to_yaml(), "local-key", "management-secret").is_ok()
        );

        for unsafe_yaml in [
            config.to_yaml().replace("127.0.0.1", "0.0.0.0"),
            config
                .to_yaml()
                .replace("allow-remote: false", "allow-remote: true"),
            format!("{}proxy-url: 'http://127.0.0.1:7890'\n", config.to_yaml()),
            config.to_yaml().replace("local-key", "different-key"),
        ] {
            assert!(
                validate_config_contents(&unsafe_yaml, "local-key", "management-secret").is_err()
            );
        }
    }
}
