//! Database access: connection setup and schema migrations.
//!
//! The Shack Server is the only process that opens the database (see the project
//! specification, Section 8.1). Migrations live in `migrations/` and are embedded in the
//! binary, then applied automatically on startup.

use std::path::Path;
use std::str::FromStr;

use sqlx::SqlitePool;
use sqlx::migrate::{MigrateError, Migrator};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};

/// The migrations, embedded at compile time.
static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

/// Opens (creating it if needed) the database file at `path`.
///
/// Uses write-ahead logging, so readers are not blocked by the single writer, and enforces
/// foreign keys, which SQLite leaves off by default.
pub async fn open(path: &Path) -> Result<SqlitePool, sqlx::Error> {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .foreign_keys(true);
    SqlitePoolOptions::new().connect_with(options).await
}

/// Opens a private in-memory database, for tests.
///
/// Every SQLite connection to `:memory:` gets its own database, so the pool is limited to a
/// single connection that is never recycled.
pub async fn open_in_memory() -> Result<SqlitePool, sqlx::Error> {
    let options = SqliteConnectOptions::from_str("sqlite::memory:")?.foreign_keys(true);
    SqlitePoolOptions::new()
        .max_connections(1)
        .idle_timeout(None)
        .max_lifetime(None)
        .connect_with(options)
        .await
}

/// Applies any migrations that have not been applied yet. Safe to call on every startup.
pub async fn migrate(pool: &SqlitePool) -> Result<(), MigrateError> {
    MIGRATOR.run(pool).await
}

/// Applies migrations up to and including `version` only, for tests of a later migration's
/// handling of existing data.
pub async fn migrate_to(pool: &SqlitePool, version: i64) -> Result<(), MigrateError> {
    MIGRATOR.run_to(version, pool).await
}

/// The highest successfully applied migration version. Call after [`migrate`].
pub async fn schema_version(pool: &SqlitePool) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT COALESCE(MAX(version), 0) FROM _sqlx_migrations WHERE success = 1")
        .fetch_one(pool)
        .await
}
