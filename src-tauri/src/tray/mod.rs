mod action;

pub use action::{
    TrayAction, CLIPROXY_RESTART_ID, CLIPROXY_START_ID, CLIPROXY_STATUS_ID, CLIPROXY_STOP_ID,
    OPEN_MAIN_ID, OPEN_MANAGEMENT_ID, QUIT_ID,
};

use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{TrayIcon, TrayIconBuilder},
    AppHandle, Runtime,
};

pub const TRAY_ID: &str = "veyxis-main-tray";

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum CliProxyTrayStatus {
    #[default]
    Stopped,
    Starting,
    Running,
    Stopping,
    Failed,
}

impl CliProxyTrayStatus {
    fn label(self) -> &'static str {
        match self {
            Self::Stopped => "CLIProxyAPI: Stopped",
            Self::Starting => "CLIProxyAPI: Starting",
            Self::Running => "CLIProxyAPI: Running",
            Self::Stopping => "CLIProxyAPI: Stopping",
            Self::Failed => "CLIProxyAPI: Failed",
        }
    }

    fn can_start(self) -> bool {
        matches!(self, Self::Stopped | Self::Failed)
    }

    fn can_stop(self) -> bool {
        matches!(self, Self::Running)
    }

    fn can_restart(self) -> bool {
        matches!(self, Self::Running | Self::Failed)
    }
}

pub struct AppTray<R: Runtime> {
    pub icon: TrayIcon<R>,
    status_item: MenuItem<R>,
    start_item: MenuItem<R>,
    stop_item: MenuItem<R>,
    restart_item: MenuItem<R>,
    management_item: MenuItem<R>,
}

impl<R: Runtime> AppTray<R> {
    pub fn set_status(&self, status: CliProxyTrayStatus) -> tauri::Result<()> {
        self.start_item.set_enabled(status.can_start())?;
        self.stop_item.set_enabled(status.can_stop())?;
        self.restart_item.set_enabled(status.can_restart())?;
        self.management_item
            .set_enabled(matches!(status, CliProxyTrayStatus::Running))?;
        self.status_item.set_text(status.label())?;
        Ok(())
    }
}

/// Builds the menu bar UI and forwards only parsed, strongly typed actions to
/// the Rust coordinator. The handler remains responsible for process control,
/// window management and application shutdown.
pub fn build_tray<R, F>(
    app: &AppHandle<R>,
    initial_status: CliProxyTrayStatus,
    on_action: F,
) -> tauri::Result<AppTray<R>>
where
    R: Runtime,
    F: Fn(&AppHandle<R>, TrayAction) + Send + Sync + 'static,
{
    let open_main = MenuItem::with_id(app, OPEN_MAIN_ID, "Open Veyxis", true, None::<&str>)?;
    let status_item = MenuItem::with_id(
        app,
        CLIPROXY_STATUS_ID,
        initial_status.label(),
        false,
        None::<&str>,
    )?;
    let start = MenuItem::with_id(
        app,
        CLIPROXY_START_ID,
        "Start CLIProxyAPI",
        initial_status.can_start(),
        None::<&str>,
    )?;
    let stop = MenuItem::with_id(
        app,
        CLIPROXY_STOP_ID,
        "Stop CLIProxyAPI",
        initial_status.can_stop(),
        None::<&str>,
    )?;
    let restart = MenuItem::with_id(
        app,
        CLIPROXY_RESTART_ID,
        "Restart CLIProxyAPI",
        initial_status.can_restart(),
        None::<&str>,
    )?;
    let open_management = MenuItem::with_id(
        app,
        OPEN_MANAGEMENT_ID,
        "Open Management Center",
        matches!(initial_status, CliProxyTrayStatus::Running),
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, QUIT_ID, "Quit Veyxis", true, None::<&str>)?;
    let separator_one = PredefinedMenuItem::separator(app)?;
    let separator_two = PredefinedMenuItem::separator(app)?;
    let separator_three = PredefinedMenuItem::separator(app)?;

    let menu = Menu::with_items(
        app,
        &[
            &open_main,
            &separator_one,
            &status_item,
            &start,
            &stop,
            &restart,
            &separator_two,
            &open_management,
            &separator_three,
            &quit,
        ],
    )?;

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("Veyxis")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(move |app, event| {
            if let Some(action) = TrayAction::parse(event.id.as_ref()) {
                on_action(app, action);
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    let icon = builder.build(app)?;
    Ok(AppTray {
        icon,
        status_item,
        start_item: start,
        stop_item: stop,
        restart_item: restart,
        management_item: open_management,
    })
}

#[cfg(test)]
mod tests {
    use super::CliProxyTrayStatus;

    #[test]
    fn status_labels_are_stable_and_do_not_expose_process_details() {
        assert_eq!(CliProxyTrayStatus::Stopped.label(), "CLIProxyAPI: Stopped");
        assert_eq!(
            CliProxyTrayStatus::Starting.label(),
            "CLIProxyAPI: Starting"
        );
        assert_eq!(CliProxyTrayStatus::Running.label(), "CLIProxyAPI: Running");
        assert_eq!(
            CliProxyTrayStatus::Stopping.label(),
            "CLIProxyAPI: Stopping"
        );
        assert_eq!(CliProxyTrayStatus::Failed.label(), "CLIProxyAPI: Failed");
    }

    #[test]
    fn process_actions_follow_the_supervisor_state_machine() {
        let stopped = CliProxyTrayStatus::Stopped;
        assert!(stopped.can_start());
        assert!(!stopped.can_stop());
        assert!(!stopped.can_restart());

        let running = CliProxyTrayStatus::Running;
        assert!(!running.can_start());
        assert!(running.can_stop());
        assert!(running.can_restart());

        for transitional in [CliProxyTrayStatus::Starting, CliProxyTrayStatus::Stopping] {
            assert!(!transitional.can_start());
            assert!(!transitional.can_stop());
            assert!(!transitional.can_restart());
        }

        let failed = CliProxyTrayStatus::Failed;
        assert!(failed.can_start());
        assert!(!failed.can_stop());
        assert!(failed.can_restart());
    }
}
