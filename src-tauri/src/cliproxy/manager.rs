use std::collections::VecDeque;
use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use super::port::{check_local_port, PortStatus};
use super::process::{ProcessFailure, ProcessState};
use crate::logging::SecretRedactor;

const CLIPROXY_PORT: u16 = 8317;
const DEFAULT_LOG_CAPACITY: usize = 200;
const DEFAULT_STOP_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CliProxyPaths {
    executable: PathBuf,
    config: PathBuf,
    panel_directory: PathBuf,
    process_log: PathBuf,
}

impl CliProxyPaths {
    /// Derives every managed path from trusted application-data and home roots.
    /// No executable name or command-line argument is accepted from the UI.
    pub fn from_roots(app_data_root: &Path, home_directory: &Path) -> Self {
        Self {
            executable: app_data_root.join("bin").join("cli-proxy-api"),
            config: home_directory.join(".cli-proxy-api").join("config.yaml"),
            panel_directory: app_data_root.join("panel"),
            process_log: app_data_root.join("logs").join("cli-proxy-api-process.log"),
        }
    }

    pub fn executable(&self) -> &Path {
        &self.executable
    }

    pub fn config(&self) -> &Path {
        &self.config
    }

    pub fn panel_directory(&self) -> &Path {
        &self.panel_directory
    }

    pub fn process_log(&self) -> &Path {
        &self.process_log
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpawnSpec {
    executable: PathBuf,
    config: PathBuf,
    panel_directory: PathBuf,
    process_log: PathBuf,
}

impl From<&CliProxyPaths> for SpawnSpec {
    fn from(paths: &CliProxyPaths) -> Self {
        Self {
            executable: paths.executable.clone(),
            config: paths.config.clone(),
            panel_directory: paths.panel_directory.clone(),
            process_log: paths.process_log.clone(),
        }
    }
}

impl SpawnSpec {
    pub fn executable(&self) -> &Path {
        &self.executable
    }

    pub fn config(&self) -> &Path {
        &self.config
    }

    pub fn panel_directory(&self) -> &Path {
        &self.panel_directory
    }

    pub fn process_log(&self) -> &Path {
        &self.process_log
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProcessLogStream {
    Stdout,
    Stderr,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ProcessLogLine {
    stream: ProcessLogStream,
    text: String,
}

impl ProcessLogLine {
    pub fn new(stream: ProcessLogStream, text: impl Into<String>) -> Self {
        Self {
            stream,
            text: text.into(),
        }
    }

    pub const fn stream(&self) -> ProcessLogStream {
        self.stream
    }

    pub fn text(&self) -> &str {
        &self.text
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProcessExit {
    pub success: bool,
}

pub trait ManagedProcess: Send {
    fn id(&self) -> u32;
    fn try_wait(&mut self) -> io::Result<Option<ProcessExit>>;
    fn request_stop(&mut self) -> io::Result<()>;
    fn force_stop(&mut self) -> io::Result<()>;
    fn take_logs(&mut self) -> Vec<ProcessLogLine>;
}

pub trait ProcessBackend {
    fn validate(&self, spec: &SpawnSpec) -> Result<(), ManagerError>;
    fn spawn(&mut self, spec: &SpawnSpec) -> io::Result<Box<dyn ManagedProcess>>;
}

pub trait PortProbe {
    fn status(&self, port: u16) -> PortStatus;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct LocalPortProbe;

impl PortProbe for LocalPortProbe {
    fn status(&self, port: u16) -> PortStatus {
        check_local_port(port)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct StdProcessBackend;

impl ProcessBackend for StdProcessBackend {
    fn validate(&self, spec: &SpawnSpec) -> Result<(), ManagerError> {
        if !spec.executable.is_file() {
            return Err(ManagerError::ExecutableMissing);
        }
        if !is_executable(&spec.executable)? {
            return Err(ManagerError::ExecutableNotRunnable);
        }
        if !spec.config.is_file() {
            return Err(ManagerError::ConfigMissing);
        }
        if !spec.panel_directory.is_dir() {
            return Err(ManagerError::PanelMissing);
        }
        Ok(())
    }

    fn spawn(&mut self, spec: &SpawnSpec) -> io::Result<Box<dyn ManagedProcess>> {
        if let Some(parent) = spec.process_log.parent() {
            fs::create_dir_all(parent)?;
        }

        let mut child = Command::new(&spec.executable)
            .arg("--config")
            .arg(&spec.config)
            .env("MANAGEMENT_STATIC_PATH", &spec.panel_directory)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;

        let (sender, receiver) = mpsc::channel();
        if let Some(stdout) = child.stdout.take() {
            spawn_log_reader(
                stdout,
                ProcessLogStream::Stdout,
                sender.clone(),
                spec.process_log.clone(),
            );
        }
        if let Some(stderr) = child.stderr.take() {
            spawn_log_reader(
                stderr,
                ProcessLogStream::Stderr,
                sender,
                spec.process_log.clone(),
            );
        }

        Ok(Box::new(StdManagedProcess { child, receiver }))
    }
}

struct StdManagedProcess {
    child: Child,
    receiver: Receiver<ProcessLogLine>,
}

impl ManagedProcess for StdManagedProcess {
    fn id(&self) -> u32 {
        self.child.id()
    }

    fn try_wait(&mut self) -> io::Result<Option<ProcessExit>> {
        self.child.try_wait().map(|status| {
            status.map(|status| ProcessExit {
                success: status.success(),
            })
        })
    }

    fn request_stop(&mut self) -> io::Result<()> {
        request_normal_termination(self.child.id())
    }

    fn force_stop(&mut self) -> io::Result<()> {
        self.child.kill()
    }

    fn take_logs(&mut self) -> Vec<ProcessLogLine> {
        self.receiver.try_iter().collect()
    }
}

#[cfg(unix)]
fn request_normal_termination(pid: u32) -> io::Result<()> {
    let status = Command::new("/bin/kill")
        .arg("-TERM")
        .arg(pid.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other("SIGTERM request failed"))
    }
}

#[cfg(not(unix))]
fn request_normal_termination(_pid: u32) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "normal termination is only supported on Unix",
    ))
}

#[cfg(unix)]
fn is_executable(path: &Path) -> Result<bool, ManagerError> {
    use std::os::unix::fs::PermissionsExt;

    fs::metadata(path)
        .map(|metadata| metadata.permissions().mode() & 0o111 != 0)
        .map_err(|_| ManagerError::ExecutableMissing)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> Result<bool, ManagerError> {
    Ok(path.is_file())
}

fn spawn_log_reader(
    reader: impl Read + Send + 'static,
    stream: ProcessLogStream,
    sender: Sender<ProcessLogLine>,
    log_path: PathBuf,
) {
    thread::spawn(move || {
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(log_path)
            .ok();
        for line in BufReader::new(reader).lines().map_while(Result::ok) {
            let line = ProcessLogLine::new(stream, SecretRedactor::new().redact(&line));
            if let Some(file) = file.as_mut() {
                let label = match stream {
                    ProcessLogStream::Stdout => "stdout",
                    ProcessLogStream::Stderr => "stderr",
                };
                let _ = writeln!(file, "[{label}] {}", line.text);
            }
            if sender.send(line).is_err() {
                break;
            }
        }
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ManagerError {
    AlreadyRunning,
    ExecutableMissing,
    ExecutableNotRunnable,
    ConfigMissing,
    PanelMissing,
    PortAlreadyInUse,
    PortCheckFailed,
    StartFailed,
    StopFailed,
}

impl ManagerError {
    pub const fn error_code(self) -> &'static str {
        match self {
            Self::AlreadyRunning => "PROCESS_ALREADY_RUNNING",
            Self::ExecutableMissing | Self::ExecutableNotRunnable | Self::StartFailed => {
                "PROCESS_START_FAILED"
            }
            Self::ConfigMissing => "CONFIG_PARSE_FAILED",
            Self::PanelMissing => "PROCESS_START_FAILED",
            Self::PortAlreadyInUse => "PORT_ALREADY_IN_USE",
            Self::PortCheckFailed => "PORT_CHECK_FAILED",
            Self::StopFailed => "PROCESS_STOP_FAILED",
        }
    }
}

impl std::fmt::Display for ManagerError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.error_code())
    }
}

impl std::error::Error for ManagerError {}

pub struct ProcessSnapshot {
    state: ProcessState,
    pid: Option<u32>,
    recent_logs: Vec<ProcessLogLine>,
    last_failure: Option<ProcessFailure>,
}

impl ProcessSnapshot {
    pub const fn state(&self) -> ProcessState {
        self.state
    }

    pub const fn pid(&self) -> Option<u32> {
        self.pid
    }

    pub fn recent_logs(&self) -> &[ProcessLogLine] {
        &self.recent_logs
    }

    pub const fn last_failure(&self) -> Option<ProcessFailure> {
        self.last_failure
    }
}

pub struct CliProxyManager<B = StdProcessBackend, P = LocalPortProbe> {
    backend: B,
    port_probe: P,
    paths: CliProxyPaths,
    process: Option<Box<dyn ManagedProcess>>,
    state: ProcessState,
    recent_logs: VecDeque<ProcessLogLine>,
    log_capacity: usize,
    stop_timeout: Duration,
}

impl<B, P> Drop for CliProxyManager<B, P> {
    fn drop(&mut self) {
        let Some(process) = self.process.as_mut() else {
            return;
        };

        if process.request_stop().is_ok() {
            let deadline = Instant::now() + self.stop_timeout;
            while Instant::now() < deadline {
                match process.try_wait() {
                    Ok(Some(_)) => return,
                    Ok(None) => thread::sleep(Duration::from_millis(25)),
                    Err(_) => break,
                }
            }
        }
        let _ = force_and_wait(process.as_mut());
    }
}

impl CliProxyManager<StdProcessBackend, LocalPortProbe> {
    pub fn new(paths: CliProxyPaths) -> Self {
        Self::with_dependencies(paths, StdProcessBackend, LocalPortProbe)
    }
}

impl<B: ProcessBackend, P: PortProbe> CliProxyManager<B, P> {
    pub fn with_dependencies(paths: CliProxyPaths, backend: B, port_probe: P) -> Self {
        Self {
            backend,
            port_probe,
            paths,
            process: None,
            state: ProcessState::Stopped,
            recent_logs: VecDeque::with_capacity(DEFAULT_LOG_CAPACITY),
            log_capacity: DEFAULT_LOG_CAPACITY,
            stop_timeout: DEFAULT_STOP_TIMEOUT,
        }
    }

    #[cfg(test)]
    fn with_limits(mut self, log_capacity: usize, stop_timeout: Duration) -> Self {
        self.log_capacity = log_capacity;
        self.stop_timeout = stop_timeout;
        self
    }

    pub fn start(&mut self) -> Result<(), ManagerError> {
        self.refresh();
        if self.process.is_some()
            || matches!(
                self.state,
                ProcessState::Starting | ProcessState::Running | ProcessState::Stopping
            )
        {
            return Err(ManagerError::AlreadyRunning);
        }

        let spec = SpawnSpec::from(&self.paths);
        self.backend.validate(&spec)?;
        match self.port_probe.status(CLIPROXY_PORT) {
            PortStatus::Available => {}
            PortStatus::InUse => {
                self.state = ProcessState::Failed(ProcessFailure::PortAlreadyInUse);
                return Err(ManagerError::PortAlreadyInUse);
            }
            PortStatus::CheckFailed(_) => return Err(ManagerError::PortCheckFailed),
        }

        self.state = ProcessState::Starting;
        match self.backend.spawn(&spec) {
            Ok(process) => {
                self.process = Some(process);
                Ok(())
            }
            Err(_) => {
                self.state = ProcessState::Failed(ProcessFailure::StartFailed);
                Err(ManagerError::StartFailed)
            }
        }
    }

    pub fn mark_healthy(&mut self) -> Result<(), ManagerError> {
        self.refresh();
        if self.process.is_none() || self.state != ProcessState::Starting {
            return Err(ManagerError::StartFailed);
        }
        self.state = ProcessState::Running;
        Ok(())
    }

    pub fn stop(&mut self) -> Result<(), ManagerError> {
        self.refresh();
        let Some(process) = self.process.as_mut() else {
            self.state = ProcessState::Stopped;
            return Ok(());
        };

        self.state = ProcessState::Stopping;
        if process.request_stop().is_err() {
            match process.try_wait() {
                Ok(Some(_)) => {}
                Ok(None) => force_and_wait(process.as_mut())?,
                Err(_) => return Err(ManagerError::StopFailed),
            }
        } else {
            let deadline = Instant::now() + self.stop_timeout;
            loop {
                match process.try_wait() {
                    Ok(Some(_)) => break,
                    Ok(None) if Instant::now() < deadline => {
                        thread::sleep(Duration::from_millis(25));
                    }
                    Ok(None) => {
                        force_and_wait(process.as_mut())?;
                        break;
                    }
                    Err(_) => return Err(ManagerError::StopFailed),
                }
            }
        }

        self.drain_logs();
        self.process = None;
        self.state = ProcessState::Stopped;
        Ok(())
    }

    pub fn snapshot(&mut self) -> ProcessSnapshot {
        self.refresh();
        ProcessSnapshot {
            state: self.state,
            pid: self.process.as_ref().map(|process| process.id()),
            recent_logs: self.recent_logs.iter().cloned().collect(),
            last_failure: match self.state {
                ProcessState::Failed(failure) => Some(failure),
                _ => None,
            },
        }
    }

    fn refresh(&mut self) {
        self.drain_logs();
        let wait_result = self.process.as_mut().map(|process| process.try_wait());
        match wait_result {
            Some(Ok(Some(_))) => {
                self.drain_logs();
                self.process = None;
                self.state = match self.state {
                    ProcessState::Stopping => ProcessState::Stopped,
                    _ => ProcessState::Failed(ProcessFailure::UnexpectedExit),
                };
            }
            Some(Err(_)) => {
                self.state = ProcessState::Failed(ProcessFailure::UnexpectedExit);
            }
            Some(Ok(None)) | None => {}
        }
    }

    fn drain_logs(&mut self) {
        let Some(process) = self.process.as_mut() else {
            return;
        };
        for line in process.take_logs() {
            if self.log_capacity == 0 {
                continue;
            }
            while self.recent_logs.len() >= self.log_capacity {
                self.recent_logs.pop_front();
            }
            self.recent_logs.push_back(line);
        }
    }
}

fn force_and_wait(process: &mut dyn ManagedProcess) -> Result<(), ManagerError> {
    process.force_stop().map_err(|_| ManagerError::StopFailed)?;
    let deadline = Instant::now() + Duration::from_secs(1);
    loop {
        match process.try_wait() {
            Ok(Some(_)) => return Ok(()),
            Ok(None) if Instant::now() < deadline => {
                thread::sleep(Duration::from_millis(10));
            }
            Ok(None) | Err(_) => return Err(ManagerError::StopFailed),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    struct FakeState {
        spawn_count: usize,
        normal_stop_count: usize,
        force_stop_count: usize,
        running: bool,
        exit_on_normal_stop: bool,
        logs: Vec<ProcessLogLine>,
        last_spec: Option<SpawnSpec>,
    }

    impl Default for FakeState {
        fn default() -> Self {
            Self {
                spawn_count: 0,
                normal_stop_count: 0,
                force_stop_count: 0,
                running: false,
                exit_on_normal_stop: true,
                logs: Vec::new(),
                last_spec: None,
            }
        }
    }

    struct FakeBackend {
        state: Arc<Mutex<FakeState>>,
    }

    impl ProcessBackend for FakeBackend {
        fn validate(&self, _spec: &SpawnSpec) -> Result<(), ManagerError> {
            Ok(())
        }

        fn spawn(&mut self, spec: &SpawnSpec) -> io::Result<Box<dyn ManagedProcess>> {
            let mut state = self.state.lock().unwrap();
            state.spawn_count += 1;
            state.running = true;
            state.last_spec = Some(spec.clone());
            drop(state);
            Ok(Box::new(FakeProcess {
                state: Arc::clone(&self.state),
            }))
        }
    }

    struct FakeProcess {
        state: Arc<Mutex<FakeState>>,
    }

    impl ManagedProcess for FakeProcess {
        fn id(&self) -> u32 {
            42
        }

        fn try_wait(&mut self) -> io::Result<Option<ProcessExit>> {
            Ok((!self.state.lock().unwrap().running).then_some(ProcessExit { success: true }))
        }

        fn request_stop(&mut self) -> io::Result<()> {
            let mut state = self.state.lock().unwrap();
            state.normal_stop_count += 1;
            if state.exit_on_normal_stop {
                state.running = false;
            }
            Ok(())
        }

        fn force_stop(&mut self) -> io::Result<()> {
            let mut state = self.state.lock().unwrap();
            state.force_stop_count += 1;
            state.running = false;
            Ok(())
        }

        fn take_logs(&mut self) -> Vec<ProcessLogLine> {
            std::mem::take(&mut self.state.lock().unwrap().logs)
        }
    }

    struct FakePortProbe(PortStatus);

    impl PortProbe for FakePortProbe {
        fn status(&self, _port: u16) -> PortStatus {
            match &self.0 {
                PortStatus::Available => PortStatus::Available,
                PortStatus::InUse => PortStatus::InUse,
                PortStatus::CheckFailed(error) => {
                    PortStatus::CheckFailed(io::Error::new(error.kind(), "test error"))
                }
            }
        }
    }

    fn paths() -> CliProxyPaths {
        CliProxyPaths::from_roots(Path::new("/app-data"), Path::new("/home/test"))
    }

    fn manager(
        state: Arc<Mutex<FakeState>>,
        port: PortStatus,
    ) -> CliProxyManager<FakeBackend, FakePortProbe> {
        CliProxyManager::with_dependencies(paths(), FakeBackend { state }, FakePortProbe(port))
    }

    #[test]
    fn uses_only_fixed_paths_and_blocks_duplicate_start() {
        let state = Arc::new(Mutex::new(FakeState::default()));
        let mut manager = manager(Arc::clone(&state), PortStatus::Available);

        manager.start().unwrap();
        assert_eq!(manager.start(), Err(ManagerError::AlreadyRunning));
        let state = state.lock().unwrap();
        assert_eq!(state.spawn_count, 1);
        let spec = state.last_spec.as_ref().unwrap();
        assert_eq!(spec.executable(), Path::new("/app-data/bin/cli-proxy-api"));
        assert_eq!(
            spec.config(),
            Path::new("/home/test/.cli-proxy-api/config.yaml")
        );
        assert_eq!(spec.panel_directory(), Path::new("/app-data/panel"));
        assert_eq!(
            spec.process_log(),
            Path::new("/app-data/logs/cli-proxy-api-process.log")
        );
    }

    #[test]
    fn refuses_to_spawn_when_port_is_in_use() {
        let state = Arc::new(Mutex::new(FakeState::default()));
        let mut manager = manager(Arc::clone(&state), PortStatus::InUse);

        assert_eq!(manager.start(), Err(ManagerError::PortAlreadyInUse));
        assert_eq!(state.lock().unwrap().spawn_count, 0);
        assert_eq!(
            manager.snapshot().state(),
            ProcessState::Failed(ProcessFailure::PortAlreadyInUse)
        );
    }

    #[test]
    fn retains_only_the_most_recent_output() {
        let state = Arc::new(Mutex::new(FakeState::default()));
        let mut manager =
            manager(Arc::clone(&state), PortStatus::Available).with_limits(2, Duration::ZERO);
        manager.start().unwrap();
        state.lock().unwrap().logs = vec![
            ProcessLogLine::new(ProcessLogStream::Stdout, "one"),
            ProcessLogLine::new(ProcessLogStream::Stderr, "two"),
            ProcessLogLine::new(ProcessLogStream::Stdout, "three"),
        ];

        let snapshot = manager.snapshot();
        assert_eq!(snapshot.recent_logs().len(), 2);
        assert_eq!(snapshot.recent_logs()[0].text(), "two");
        assert_eq!(snapshot.recent_logs()[1].text(), "three");
    }

    #[test]
    fn stops_normally_when_process_exits_before_timeout() {
        let state = Arc::new(Mutex::new(FakeState {
            exit_on_normal_stop: true,
            ..FakeState::default()
        }));
        let mut manager = manager(Arc::clone(&state), PortStatus::Available);
        manager.start().unwrap();
        manager.mark_healthy().unwrap();

        manager.stop().unwrap();
        let state = state.lock().unwrap();
        assert_eq!(state.normal_stop_count, 1);
        assert_eq!(state.force_stop_count, 0);
        drop(state);
        assert_eq!(manager.snapshot().state(), ProcessState::Stopped);
    }

    #[test]
    fn force_stops_after_timeout() {
        let state = Arc::new(Mutex::new(FakeState {
            exit_on_normal_stop: false,
            ..FakeState::default()
        }));
        let mut manager =
            manager(Arc::clone(&state), PortStatus::Available).with_limits(10, Duration::ZERO);
        manager.start().unwrap();

        manager.stop().unwrap();
        let state = state.lock().unwrap();
        assert_eq!(state.normal_stop_count, 1);
        assert_eq!(state.force_stop_count, 1);
    }

    #[test]
    fn records_unexpected_child_exit_in_snapshot() {
        let state = Arc::new(Mutex::new(FakeState::default()));
        let mut manager = manager(Arc::clone(&state), PortStatus::Available);
        manager.start().unwrap();
        manager.mark_healthy().unwrap();
        state.lock().unwrap().running = false;

        let snapshot = manager.snapshot();
        assert_eq!(
            snapshot.state(),
            ProcessState::Failed(ProcessFailure::UnexpectedExit)
        );
        assert_eq!(
            snapshot.last_failure(),
            Some(ProcessFailure::UnexpectedExit)
        );
        assert_eq!(snapshot.pid(), None);
    }

    #[test]
    fn dropping_manager_stops_the_child() {
        let state = Arc::new(Mutex::new(FakeState {
            exit_on_normal_stop: true,
            ..FakeState::default()
        }));
        {
            let mut manager = manager(Arc::clone(&state), PortStatus::Available);
            manager.start().unwrap();
        }

        let state = state.lock().unwrap();
        assert_eq!(state.normal_stop_count, 1);
        assert_eq!(state.force_stop_count, 0);
    }

    #[test]
    fn redacts_sensitive_child_output_before_any_sink() {
        let output = SecretRedactor::new().redact("Authorization: Bearer top-secret");
        assert!(!output.contains("top-secret"));
        assert_eq!(
            SecretRedactor::new().redact("server listening on 127.0.0.1"),
            "server listening on 127.0.0.1"
        );
    }
}
