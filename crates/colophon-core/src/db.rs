use sqlx::SqlitePool;

/// Runs embedded `SQLite` migrations against the provided pool.
pub async fn run_migrations(pool: &SqlitePool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("../../migrations").run(pool).await
}
