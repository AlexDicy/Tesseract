//! [`Storage`](tesseract_core::Storage) in SQLite or PostgreSQL.
//!
//! Both databases run the same queries, which are in `queries`. Each database has a module
//! with its connection, its types and what else differs, and includes the queries from there.

mod backup;
mod postgres;
mod sqlite;

pub use backup::Backups;
pub use postgres::PostgresStorage;
pub use sqlite::SqliteStorage;
