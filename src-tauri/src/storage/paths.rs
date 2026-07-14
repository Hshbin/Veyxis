use std::{fs, path::PathBuf};
use tauri::{AppHandle, Manager};

#[derive(Clone)]
pub struct AppPaths {
    pub root: PathBuf,
    pub database: PathBuf,
    pub bin: PathBuf,
    pub panel: PathBuf,
    pub logs: PathBuf,
}

impl AppPaths {
    pub fn initialize(app: &AppHandle) -> Result<Self, std::io::Error> {
        let root = app
            .path()
            .app_data_dir()
            .map_err(|error| std::io::Error::other(error.to_string()))?;

        for directory in [
            "state",
            "bin",
            "config",
            "logs",
            "panel",
            "backups",
            "update-cache",
        ] {
            fs::create_dir_all(root.join(directory))?;
        }

        Ok(Self {
            database: root.join("app.db"),
            bin: root.join("bin"),
            panel: root.join("panel"),
            logs: root.join("logs"),
            root,
        })
    }
}
