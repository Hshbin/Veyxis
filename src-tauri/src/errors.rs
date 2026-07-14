use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Unable to initialize application storage")]
    Storage(#[from] std::io::Error),
    #[error("Unable to initialize application database")]
    Database(#[from] rusqlite::Error),
    #[error("Unable to access the operating system keychain")]
    Keychain(#[from] keyring::Error),
}

#[derive(Serialize)]
struct AppErrorPayload<'a> {
    code: &'a str,
    message: String,
    user_action: Option<&'a str>,
    details_id: Option<&'a str>,
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let (code, user_action) = match self {
            Self::Storage(_) => (
                "STORAGE_INITIALIZATION_FAILED",
                Some("检查应用数据目录权限"),
            ),
            Self::Database(_) => (
                "DATABASE_INITIALIZATION_FAILED",
                Some("检查应用数据目录是否可写"),
            ),
            Self::Keychain(_) => ("KEYCHAIN_ACCESS_FAILED", Some("允许应用访问 macOS 钥匙串")),
        };

        AppErrorPayload {
            code,
            message: self.to_string(),
            user_action,
            details_id: None,
        }
        .serialize(serializer)
    }
}
