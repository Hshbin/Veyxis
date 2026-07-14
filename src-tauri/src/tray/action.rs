pub const OPEN_MAIN_ID: &str = "tray.open-main";
pub const CLIPROXY_STATUS_ID: &str = "tray.cliproxy-status";
pub const CLIPROXY_START_ID: &str = "tray.cliproxy-start";
pub const CLIPROXY_STOP_ID: &str = "tray.cliproxy-stop";
pub const CLIPROXY_RESTART_ID: &str = "tray.cliproxy-restart";
pub const OPEN_MANAGEMENT_ID: &str = "tray.open-management";
pub const QUIT_ID: &str = "tray.quit";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TrayAction {
    OpenMain,
    StartCliProxy,
    StopCliProxy,
    RestartCliProxy,
    OpenManagementCenter,
    Quit,
}

impl TrayAction {
    pub fn parse(id: &str) -> Option<Self> {
        match id {
            OPEN_MAIN_ID => Some(Self::OpenMain),
            CLIPROXY_START_ID => Some(Self::StartCliProxy),
            CLIPROXY_STOP_ID => Some(Self::StopCliProxy),
            CLIPROXY_RESTART_ID => Some(Self::RestartCliProxy),
            OPEN_MANAGEMENT_ID => Some(Self::OpenManagementCenter),
            QUIT_ID => Some(Self::Quit),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_actionable_menu_id() {
        for (id, expected) in [
            (OPEN_MAIN_ID, TrayAction::OpenMain),
            (CLIPROXY_START_ID, TrayAction::StartCliProxy),
            (CLIPROXY_STOP_ID, TrayAction::StopCliProxy),
            (CLIPROXY_RESTART_ID, TrayAction::RestartCliProxy),
            (OPEN_MANAGEMENT_ID, TrayAction::OpenManagementCenter),
            (QUIT_ID, TrayAction::Quit),
        ] {
            assert_eq!(TrayAction::parse(id), Some(expected));
        }
    }

    #[test]
    fn ignores_status_and_unknown_menu_ids() {
        assert_eq!(TrayAction::parse(CLIPROXY_STATUS_ID), None);
        assert_eq!(TrayAction::parse("tray.unknown"), None);
        assert_eq!(TrayAction::parse(""), None);
    }

    #[test]
    fn parsing_is_exact_and_case_sensitive() {
        assert_eq!(TrayAction::parse("tray.open-main.extra"), None);
        assert_eq!(TrayAction::parse("TRAY.OPEN-MAIN"), None);
    }
}
