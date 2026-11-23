use std::path::{Path, PathBuf};
use std::time::Duration;

use sqlx::migrate::Migrator;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::{ConnectOptions, SqlitePool};
use thiserror::Error;

#[derive(Debug)]
pub struct Database {
    pub pool: SqlitePool,
    backup_path: PathBuf,
    pub(super) backup_lock: tokio::sync::Mutex<()>
}

#[derive(Debug, Error)]
pub enum InitDatabaseError {
    #[error("creating the database directory")]
    Directory(#[from] std::io::Error),

    #[error("initializing the database schema")]
    Schema(#[from] sqlx::migrate::MigrateError)
}

impl Database {
    pub async fn init(
        path: impl AsRef<Path>,
        backup_path: impl Into<PathBuf>,
        migrations: &Migrator
    ) -> Result<Self, InitDatabaseError> {
        let path = path.as_ref();
        tracing::info!(path = %path.display(), "initializing database");
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Full)
            .busy_timeout(Duration::from_secs(5))
            .disable_statement_logging();
        let pool = SqlitePoolOptions::new().max_connections(4).connect_lazy_with(options);
        if let Some(parent) = path.parent().filter(|path| !path.as_os_str().is_empty()) {
            tokio::fs::create_dir_all(parent).await?;
        }
        tracing::debug!("applying database migrations");
        migrations.run(&pool).await?;
        tracing::info!("database initialized; migrations complete");
        Ok(Self { pool, backup_path: backup_path.into(), backup_lock: Default::default() })
    }

    pub fn backup_path(&self) -> PathBuf {
        self.backup_path.clone()
    }
}
