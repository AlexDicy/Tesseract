//! [`Storage`](tesseract_core::Storage) in SQLite or PostgreSQL.
//!
//! Both databases run the same queries, which are in `queries`. Each database has a module
//! with its connection, its types and what else differs, and includes the queries from there.

mod backup;
mod copy;
mod postgres;
mod sqlite;

pub use backup::Backups;
pub use copy::copy_to_postgres;
pub use postgres::PostgresStorage;
pub use sqlite::SqliteStorage;

use sqlx::migrate::MigrateError;
use tesseract_core::Error;

fn update_failure(error: MigrateError) -> Error {
    match error {
        MigrateError::VersionMissing(_) => {
            Error::storage("a newer version of Tesseract has updated this database")
        }
        error => Error::storage(error),
    }
}
