//! CLIProxyAPI domain models.
//!
//! The process manager exposes only a fixed CLIProxyAPI launch specification;
//! Tauri commands and HTTP I/O remain in the application layer.

pub mod config;
pub mod health;
pub mod manager;
pub mod port;
pub mod process;

pub use config::{CliProxyConfig, ConfigError};
pub use health::{HealthCheckConfig, HealthCheckError, HealthCheckTarget};
pub use manager::{
    CliProxyManager, CliProxyPaths, LocalPortProbe, ManagedProcess, ManagerError, PortProbe,
    ProcessBackend, ProcessExit, ProcessLogLine, ProcessLogStream, ProcessSnapshot, SpawnSpec,
    StdProcessBackend,
};
pub use port::{check_local_port, PortStatus};
pub use process::{ProcessEventError, ProcessFailure, ProcessState};
