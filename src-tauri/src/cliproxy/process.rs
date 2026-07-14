#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProcessFailure {
    StartFailed,
    PortAlreadyInUse,
    ConfigInvalid,
    HealthCheckTimeout,
    UnexpectedExit,
}

impl ProcessFailure {
    pub const fn error_code(self) -> &'static str {
        match self {
            Self::StartFailed => "PROCESS_START_FAILED",
            Self::PortAlreadyInUse => "PORT_ALREADY_IN_USE",
            Self::ConfigInvalid => "CONFIG_PARSE_FAILED",
            Self::HealthCheckTimeout => "HEALTH_CHECK_TIMEOUT",
            Self::UnexpectedExit => "PROCESS_START_FAILED",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProcessState {
    #[default]
    Stopped,
    Starting,
    Running,
    Stopping,
    Failed(ProcessFailure),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProcessEventError {
    pub state: ProcessState,
    pub event: &'static str,
}

impl std::fmt::Display for ProcessEventError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "event '{}' is invalid while process is {:?}",
            self.event, self.state
        )
    }
}

impl std::error::Error for ProcessEventError {}

impl ProcessState {
    pub fn start(self) -> Result<Self, ProcessEventError> {
        match self {
            Self::Stopped | Self::Failed(_) => Ok(Self::Starting),
            state => Err(invalid(state, "start")),
        }
    }

    pub fn health_passed(self) -> Result<Self, ProcessEventError> {
        match self {
            Self::Starting => Ok(Self::Running),
            state => Err(invalid(state, "health_passed")),
        }
    }

    pub fn stop(self) -> Result<Self, ProcessEventError> {
        match self {
            Self::Running => Ok(Self::Stopping),
            state => Err(invalid(state, "stop")),
        }
    }

    pub fn process_exited(self) -> Result<Self, ProcessEventError> {
        match self {
            Self::Stopping => Ok(Self::Stopped),
            Self::Starting | Self::Running => Ok(Self::Failed(ProcessFailure::UnexpectedExit)),
            state => Err(invalid(state, "process_exited")),
        }
    }

    pub const fn fail(self, failure: ProcessFailure) -> Self {
        Self::Failed(failure)
    }

    pub fn reset(self) -> Result<Self, ProcessEventError> {
        match self {
            Self::Failed(_) => Ok(Self::Stopped),
            state => Err(invalid(state, "reset")),
        }
    }
}

const fn invalid(state: ProcessState, event: &'static str) -> ProcessEventError {
    ProcessEventError { state, event }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_successful_lifecycle() {
        let state = ProcessState::Stopped
            .start()
            .unwrap()
            .health_passed()
            .unwrap()
            .stop()
            .unwrap()
            .process_exited()
            .unwrap();
        assert_eq!(state, ProcessState::Stopped);
    }

    #[test]
    fn unexpected_exit_is_failure() {
        let state = ProcessState::Running.process_exited().unwrap();
        assert_eq!(state, ProcessState::Failed(ProcessFailure::UnexpectedExit));
    }

    #[test]
    fn failure_can_retry_or_reset() {
        let failed = ProcessState::Starting.fail(ProcessFailure::HealthCheckTimeout);
        assert_eq!(failed.start().unwrap(), ProcessState::Starting);
        assert_eq!(failed.reset().unwrap(), ProcessState::Stopped);
    }

    #[test]
    fn rejects_invalid_transition() {
        let error = ProcessState::Stopped.health_passed().unwrap_err();
        assert_eq!(error.event, "health_passed");
        assert_eq!(error.state, ProcessState::Stopped);
    }
}
