pub mod cliproxy;
pub mod commands;
pub mod errors;
pub mod logging;
pub mod storage;
pub mod tray;

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tauri::{Manager, State};

use cliproxy::CliProxyPaths;
use commands::{
    get_cliproxy_status, open_cliproxy_management, restart_cliproxy, start_cliproxy, stop_cliproxy,
    CliProxyService,
};
use errors::AppError;
use storage::{database, paths::AppPaths};
use tray::{build_tray, AppTray, CliProxyTrayStatus, TrayAction};

const CLIPROXY_VERSION: &str = "7.2.74";
const CLIPROXY_BINARY_HASH: &str =
    "5f726bc571a5a777c2a8a72577f98caf56c9d30f166aa1d051ec6afe933983e6";
const MANAGEMENT_HTML_HASH: &str =
    "941a49a619a719a59e4c7917c6888a53eb3f41a4fa2fbb5c1cc94f2d1fc9cd4b";

struct AppState {
    paths: AppPaths,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BootstrapState {
    app_name: &'static str,
    version: &'static str,
    data_dir: PathBuf,
    database_ready: bool,
    keychain_available: bool,
    network_mode: &'static str,
}

#[tauri::command]
fn get_bootstrap_state(state: State<'_, AppState>) -> Result<BootstrapState, AppError> {
    Ok(BootstrapState {
        app_name: "Veyxis",
        version: env!("CARGO_PKG_VERSION"),
        data_dir: state.paths.root.clone(),
        database_ready: state.paths.database.exists(),
        keychain_available: cfg!(target_os = "macos"),
        network_mode: "direct",
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                .build(),
        )
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let paths = AppPaths::initialize(app.handle())?;
            database::initialize(&paths.database)?;
            deploy_bundled_components(app.handle(), &paths)?;
            let home = app.path().home_dir()?;
            let cli_paths = CliProxyPaths::from_roots(&paths.root, &home);
            app.manage(CliProxyService::new(
                cli_paths,
                Some(CLIPROXY_VERSION.to_owned()),
            )?);

            let tray = build_tray(
                app.handle(),
                CliProxyTrayStatus::Stopped,
                handle_tray_action,
            )?;
            app.manage(tray);

            if let Some(window) = app.get_webview_window("main") {
                let window_for_event = window.clone();
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = window_for_event.hide();
                    }
                });
            }
            log::info!("application storage initialized");
            app.manage(AppState { paths });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_bootstrap_state,
            get_cliproxy_status,
            start_cliproxy,
            stop_cliproxy,
            restart_cliproxy,
            open_cliproxy_management
        ])
        .build(tauri::generate_context!())
        .expect("error while building Veyxis");

    app.run(|_, _| {});
}

fn handle_tray_action(app: &tauri::AppHandle, action: TrayAction) {
    match action {
        TrayAction::OpenMain => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }
        TrayAction::StartCliProxy => {
            run_tray_process_action(app, CliProxyTrayStatus::Starting, |app| {
                app.state::<CliProxyService>()
                    .inner()
                    .clone()
                    .start()
                    .map(|_| CliProxyTrayStatus::Running)
            })
        }
        TrayAction::StopCliProxy => {
            run_tray_process_action(app, CliProxyTrayStatus::Stopping, |app| {
                app.state::<CliProxyService>()
                    .inner()
                    .clone()
                    .stop()
                    .map(|_| CliProxyTrayStatus::Stopped)
            })
        }
        TrayAction::RestartCliProxy => {
            run_tray_process_action(app, CliProxyTrayStatus::Starting, |app| {
                app.state::<CliProxyService>()
                    .inner()
                    .clone()
                    .restart()
                    .map(|_| CliProxyTrayStatus::Running)
            })
        }
        TrayAction::OpenManagementCenter => {
            let _ = open_cliproxy_management(app.clone(), app.state::<CliProxyService>());
        }
        TrayAction::Quit => {
            let app = app.clone();
            std::thread::spawn(move || {
                let service = app.state::<CliProxyService>().inner().clone();
                let _ = service.stop();
                app.exit(0);
            });
        }
    }
}

fn run_tray_process_action<F>(app: &tauri::AppHandle, pending: CliProxyTrayStatus, operation: F)
where
    F: FnOnce(&tauri::AppHandle) -> Result<CliProxyTrayStatus, commands::cliproxy::CommandError>
        + Send
        + 'static,
{
    set_tray_status(app, pending);
    let app = app.clone();
    std::thread::spawn(move || {
        let status = operation(&app).unwrap_or(CliProxyTrayStatus::Failed);
        set_tray_status(&app, status);
    });
}

fn set_tray_status(app: &tauri::AppHandle, status: CliProxyTrayStatus) {
    if let Some(tray) = app.try_state::<AppTray<tauri::Wry>>() {
        let _ = tray.set_status(status);
    }
}

fn deploy_bundled_components(
    app: &tauri::AppHandle,
    paths: &AppPaths,
) -> Result<(), Box<dyn std::error::Error>> {
    let resources = app.path().resource_dir()?;
    deploy_verified_file(
        &resources.join("binaries/cli-proxy-api-aarch64-apple-darwin"),
        &paths.bin.join("cli-proxy-api"),
        CLIPROXY_BINARY_HASH,
        true,
    )?;
    deploy_verified_file(
        &resources.join("resources/management.html"),
        &paths.panel.join("management.html"),
        MANAGEMENT_HTML_HASH,
        false,
    )?;
    Ok(())
}

fn deploy_verified_file(
    source: &Path,
    destination: &Path,
    expected_hash: &str,
    executable: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    if sha256(source)? != expected_hash {
        return Err("bundled component hash mismatch".into());
    }
    if destination.exists() {
        if destination.is_file() && sha256(destination)? == expected_hash {
            return Ok(());
        }
        return Err("runtime component differs from the verified bundled version".into());
    }
    let parent = destination
        .parent()
        .ok_or("component destination has no parent")?;
    fs::create_dir_all(parent)?;
    let temporary =
        destination.with_extension(format!("veyxis-new-{}", uuid::Uuid::new_v4().simple()));
    fs::copy(source, &temporary)?;
    fs::OpenOptions::new()
        .write(true)
        .open(&temporary)?
        .sync_all()?;
    if sha256(&temporary)? != expected_hash {
        let _ = fs::remove_file(&temporary);
        return Err("staged component hash mismatch".into());
    }
    #[cfg(unix)]
    if executable {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&temporary, fs::Permissions::from_mode(0o755))?;
    }
    #[cfg(not(unix))]
    let _ = executable;
    fs::rename(temporary, destination)?;
    Ok(())
}

fn sha256(path: &Path) -> Result<String, std::io::Error> {
    let bytes = fs::read(path)?;
    let digest = Sha256::digest(bytes);
    Ok(digest.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deploys_verified_component_without_overwriting_unknown_runtime_file() {
        let directory = std::env::temp_dir().join(format!(
            "veyxis-component-test-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&directory).unwrap();
        let source = directory.join("source.bin");
        let destination = directory.join("runtime/component.bin");
        fs::write(&source, b"verified component").unwrap();
        let expected = sha256(&source).unwrap();

        deploy_verified_file(&source, &destination, &expected, false).unwrap();
        assert_eq!(fs::read(&destination).unwrap(), b"verified component");

        fs::write(&destination, b"unknown runtime update").unwrap();
        assert!(deploy_verified_file(&source, &destination, &expected, false).is_err());
        assert_eq!(fs::read(&destination).unwrap(), b"unknown runtime update");
        let _ = fs::remove_dir_all(directory);
    }
}
