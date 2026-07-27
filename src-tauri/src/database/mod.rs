pub mod conversations;
pub mod messages;
pub mod providers;
pub mod settings;
pub mod workspaces;

use sqlx::SqlitePool;

use crate::error::AppError;

pub type DbPool = SqlitePool;

/// Run all SQL migrations against the given pool
pub async fn run_migrations(pool: &SqlitePool) -> Result<(), AppError> {
    // Enable WAL mode and foreign keys
    sqlx::query("PRAGMA journal_mode=WAL").execute(pool).await
        .map_err(|e| AppError::Database(format!("Failed to set WAL mode: {e}")))?;
    sqlx::query("PRAGMA foreign_keys=ON").execute(pool).await
        .map_err(|e| AppError::Database(format!("Failed to enable foreign keys: {e}")))?;

    // Run migration files in order
    let migrations = [
        (1, include_str!("../../migrations/0001_initial.sql")),
        (2, include_str!("../../migrations/0002_clipboard.sql")),
        (3, include_str!("../../migrations/0003_audit_events.sql")),
    ];

    // Create migration tracking table
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS _omniai_migrations (
            version INTEGER PRIMARY KEY,
            applied_at TEXT NOT NULL DEFAULT (datetime('now'))
        )"
    )
    .execute(pool)
    .await
    .map_err(|e| AppError::Database(format!("Failed to create migration table: {e}")))?;

    for (version, sql) in &migrations {
        let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM _omniai_migrations WHERE version = ?")
            .bind(version)
            .fetch_one(pool)
            .await
            .map_err(|e| AppError::Database(format!("Migration check failed: {e}")))?;

        if count.0 == 0 {
            sqlx::raw_sql(sql)
                .execute(pool)
                .await
                .map_err(|e| AppError::Database(format!("Migration {version} failed: {e}")))?;

            sqlx::query("INSERT INTO _omniai_migrations (version) VALUES (?)")
                .bind(version)
                .execute(pool)
                .await
                .map_err(|e| AppError::Database(format!("Migration tracking failed: {e}")))?;

            log::info!("Applied database migration v{version}");
        }
    }

    Ok(())
}

pub fn map_db_error(e: impl std::fmt::Display) -> AppError {
    AppError::Database(e.to_string())
}
