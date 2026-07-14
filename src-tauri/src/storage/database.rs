use rusqlite::Connection;
use std::path::Path;

const MIGRATIONS: &[(i64, &str)] = &[(
    1,
    r#"
CREATE TABLE IF NOT EXISTS app_settings (
  key TEXT PRIMARY KEY,
  value_json TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS providers (
  id TEXT PRIMARY KEY,
  app_type TEXT NOT NULL,
  name TEXT NOT NULL,
  provider_type TEXT NOT NULL,
  base_url TEXT,
  api_key_ref TEXT,
  config_json TEXT NOT NULL,
  is_builtin INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS component_versions (
  component TEXT PRIMARY KEY,
  current_version TEXT NOT NULL,
  bundled_version TEXT,
  backup_version TEXT,
  installed_path TEXT,
  sha256 TEXT,
  updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS update_history (
  id TEXT PRIMARY KEY,
  component TEXT NOT NULL,
  from_version TEXT,
  to_version TEXT NOT NULL,
  status TEXT NOT NULL,
  message TEXT,
  created_at TEXT NOT NULL
);
"#,
)];

pub fn initialize(path: &Path) -> Result<(), rusqlite::Error> {
    let mut connection = Connection::open(path)?;
    connection.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA foreign_keys = ON;
         CREATE TABLE IF NOT EXISTS schema_migrations (
           version INTEGER PRIMARY KEY,
           applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
         );",
    )?;

    for (version, sql) in MIGRATIONS {
        let applied: bool = connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version = ?1)",
            [version],
            |row| row.get(0),
        )?;
        if !applied {
            let transaction = connection.transaction()?;
            transaction.execute_batch(sql)?;
            transaction.execute(
                "INSERT INTO schema_migrations(version) VALUES (?1)",
                [version],
            )?;
            transaction.commit()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_DATABASE_ID: AtomicU64 = AtomicU64::new(0);

    struct TestDatabase {
        directory: std::path::PathBuf,
        path: std::path::PathBuf,
    }

    impl TestDatabase {
        fn new() -> Self {
            let id = NEXT_DATABASE_ID.fetch_add(1, Ordering::Relaxed);
            let directory =
                std::env::temp_dir().join(format!("veyxis-db-test-{}-{id}", std::process::id()));
            std::fs::create_dir_all(&directory).unwrap();
            let path = directory.join("app.db");
            Self { directory, path }
        }
    }

    impl Drop for TestDatabase {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.directory);
        }
    }

    #[test]
    fn initializes_expected_tables() {
        let database = TestDatabase::new();
        initialize(&database.path).unwrap();
        let connection = Connection::open(&database.path).unwrap();
        let mut statement = connection
            .prepare(
                "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
            )
            .unwrap();
        let mut tables: Vec<String> = statement
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        tables.sort();

        assert_eq!(
            tables,
            [
                "app_settings",
                "component_versions",
                "providers",
                "schema_migrations",
                "update_history",
            ]
        );
    }

    #[test]
    fn uses_write_ahead_logging() {
        let database = TestDatabase::new();
        initialize(&database.path).unwrap();
        let connection = Connection::open(&database.path).unwrap();
        let journal_mode: String = connection
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))
            .unwrap();

        assert_eq!(journal_mode.to_ascii_lowercase(), "wal");
    }

    #[test]
    fn migrations_are_idempotent() {
        let database = TestDatabase::new();
        initialize(&database.path).unwrap();
        initialize(&database.path).unwrap();
        let connection = Connection::open(&database.path).unwrap();
        let migrations: i64 = connection
            .query_row("SELECT COUNT(*) FROM schema_migrations", [], |row| {
                row.get(0)
            })
            .unwrap();

        assert_eq!(migrations, 1);
        let version: i64 = connection
            .query_row("SELECT version FROM schema_migrations", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(version, 1);
    }

    #[test]
    fn schema_does_not_contain_raw_secret_columns() {
        const FORBIDDEN_COLUMNS: &[&str] = &[
            "api_key",
            "access_token",
            "refresh_token",
            "id_token",
            "token",
            "cookie",
            "password",
            "secret",
            "subscription_url",
        ];

        let database = TestDatabase::new();
        initialize(&database.path).unwrap();
        let connection = Connection::open(&database.path).unwrap();
        let mut table_statement = connection
            .prepare(
                "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
            )
            .unwrap();
        let tables: Vec<String> = table_statement
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();

        for table in tables {
            let escaped_table = table.replace('"', "\"\"");
            let mut column_statement = connection
                .prepare(&format!("PRAGMA table_info(\"{escaped_table}\")"))
                .unwrap();
            let columns: Vec<String> = column_statement
                .query_map([], |row| row.get(1))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap();

            for column in columns {
                assert!(
                    !FORBIDDEN_COLUMNS.contains(&column.as_str()),
                    "table {table} must not persist raw secret column {column}"
                );
            }
        }
    }
}
