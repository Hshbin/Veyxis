use std::time::Duration;

const LOOPBACK_HOST: &str = "127.0.0.1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HealthCheckTarget {
    ProcessAlive,
    TcpPort,
    ManagementPage,
    ModelsApi,
}

impl HealthCheckTarget {
    pub const fn path(self) -> Option<&'static str> {
        match self {
            Self::ManagementPage => Some("/management.html"),
            Self::ModelsApi => Some("/v1/models"),
            Self::ProcessAlive | Self::TcpPort => None,
        }
    }

    pub const fn requires_api_key(self) -> bool {
        matches!(self, Self::ModelsApi)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HealthCheckError {
    EmptyApiKey,
    InvalidApiKey,
    ZeroPort,
    ZeroTimeout,
    ZeroPollInterval,
    PollIntervalExceedsTimeout,
}

impl std::fmt::Display for HealthCheckError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::EmptyApiKey => "health check API key must not be empty",
            Self::InvalidApiKey => "health check API key must not contain line breaks",
            Self::ZeroPort => "health check port must not be zero",
            Self::ZeroTimeout => "health check timeout must not be zero",
            Self::ZeroPollInterval => "health check poll interval must not be zero",
            Self::PollIntervalExceedsTimeout => "poll interval must not exceed timeout",
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for HealthCheckError {}

#[derive(Clone, PartialEq, Eq)]
pub struct HealthCheckConfig {
    port: u16,
    timeout: Duration,
    poll_interval: Duration,
    api_key: String,
}

impl std::fmt::Debug for HealthCheckConfig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("HealthCheckConfig")
            .field("port", &self.port)
            .field("timeout", &self.timeout)
            .field("poll_interval", &self.poll_interval)
            .field("api_key", &"<redacted>")
            .finish()
    }
}

impl HealthCheckConfig {
    pub fn for_local_api(api_key: impl Into<String>) -> Result<Self, HealthCheckError> {
        Self::new(
            8317,
            Duration::from_secs(30),
            Duration::from_millis(500),
            api_key,
        )
    }

    pub fn new(
        port: u16,
        timeout: Duration,
        poll_interval: Duration,
        api_key: impl Into<String>,
    ) -> Result<Self, HealthCheckError> {
        let api_key = api_key.into();
        if api_key.is_empty() {
            return Err(HealthCheckError::EmptyApiKey);
        }
        if api_key.contains('\r') || api_key.contains('\n') {
            return Err(HealthCheckError::InvalidApiKey);
        }
        if port == 0 {
            return Err(HealthCheckError::ZeroPort);
        }
        if timeout.is_zero() {
            return Err(HealthCheckError::ZeroTimeout);
        }
        if poll_interval.is_zero() {
            return Err(HealthCheckError::ZeroPollInterval);
        }
        if poll_interval > timeout {
            return Err(HealthCheckError::PollIntervalExceedsTimeout);
        }
        Ok(Self {
            port,
            timeout,
            poll_interval,
            api_key,
        })
    }

    pub const fn host(&self) -> &'static str {
        LOOPBACK_HOST
    }

    pub const fn port(&self) -> u16 {
        self.port
    }

    pub const fn timeout(&self) -> Duration {
        self.timeout
    }

    pub const fn poll_interval(&self) -> Duration {
        self.poll_interval
    }

    /// Only the Rust HTTP layer should use this value to construct the local
    /// `/v1/models` authorization header. It must never be logged or returned
    /// to the frontend.
    pub fn api_key(&self) -> &str {
        &self.api_key
    }

    pub fn base_url(&self) -> String {
        format!("http://{LOOPBACK_HOST}:{}", self.port)
    }

    pub const fn targets(&self) -> [HealthCheckTarget; 4] {
        [
            HealthCheckTarget::ProcessAlive,
            HealthCheckTarget::TcpPort,
            HealthCheckTarget::ManagementPage,
            HealthCheckTarget::ModelsApi,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_local_and_cover_all_required_checks() {
        let config = HealthCheckConfig::for_local_api("local-key").unwrap();
        assert_eq!(config.host(), "127.0.0.1");
        assert_eq!(config.port(), 8317);
        assert_eq!(config.base_url(), "http://127.0.0.1:8317");
        assert_eq!(
            config.targets(),
            [
                HealthCheckTarget::ProcessAlive,
                HealthCheckTarget::TcpPort,
                HealthCheckTarget::ManagementPage,
                HealthCheckTarget::ModelsApi,
            ]
        );
        assert!(HealthCheckTarget::ModelsApi.requires_api_key());
        assert!(!HealthCheckTarget::ManagementPage.requires_api_key());
    }

    #[test]
    fn endpoint_paths_are_fixed_and_relative() {
        assert_eq!(
            HealthCheckTarget::ManagementPage.path(),
            Some("/management.html")
        );
        assert_eq!(HealthCheckTarget::ModelsApi.path(), Some("/v1/models"));
    }

    #[test]
    fn rejects_invalid_timing() {
        assert_eq!(
            HealthCheckConfig::new(8317, Duration::ZERO, Duration::from_millis(1), "key",).err(),
            Some(HealthCheckError::ZeroTimeout)
        );
        assert_eq!(
            HealthCheckConfig::new(8317, Duration::from_secs(1), Duration::from_secs(2), "key",)
                .err(),
            Some(HealthCheckError::PollIntervalExceedsTimeout)
        );
    }

    #[test]
    fn requires_and_redacts_api_key() {
        assert_eq!(
            HealthCheckConfig::for_local_api("").err(),
            Some(HealthCheckError::EmptyApiKey)
        );
        assert_eq!(
            HealthCheckConfig::for_local_api("key\r\nInjected: header").err(),
            Some(HealthCheckError::InvalidApiKey)
        );

        let config = HealthCheckConfig::for_local_api("local-key").unwrap();
        let output = format!("{config:?}");
        assert_eq!(config.api_key(), "local-key");
        assert!(!output.contains("local-key"));
        assert!(output.contains("<redacted>"));
    }
}
