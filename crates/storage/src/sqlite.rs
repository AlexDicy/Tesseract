use std::path::Path;
use std::sync::Once;

use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use tesseract_core::{Error, Result};

#[path = "queries/mod.rs"]
mod queries;

type Database = sqlx::Sqlite;
type Connection = sqlx::SqliteConnection;
type Row = sqlx::sqlite::SqliteRow;
type Store = SqliteStorage;

const SIMILARITIES: &str = "
    SELECT records.id, 1 - vec_distance_cosine(embeddings.vector, $1)
    FROM records JOIN embeddings ON embeddings.record_id = records.id
    WHERE records.workspace_id = $2 AND embeddings.model = $3";

#[derive(Clone)]
pub struct SqliteStorage {
    pool: SqlitePool,
}

impl SqliteStorage {
    /// Creates the file and updates the tables if needed.
    ///
    /// The file must be on a local disk: write-ahead logging does not work on a network share.
    pub async fn open(path: &Path) -> Result<Self> {
        register_vector_functions();
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .foreign_keys(true);
        let pool =
            SqlitePoolOptions::new().connect_with(options).await.map_err(queries::failure)?;
        sqlx::migrate!("migrations/sqlite").run(&pool).await.map_err(Error::storage)?;
        Ok(Self { pool })
    }

    /// Writes a complete copy, which must not exist yet or be empty. Others can keep using the
    /// database.
    pub(crate) async fn copy_to(&self, path: &Path) -> Result<()> {
        let path = path.to_str().ok_or_else(|| Error::storage("the path is not valid UTF-8"))?;
        sqlx::query("VACUUM INTO $1")
            .bind(path)
            .execute(&self.pool)
            .await
            .map_err(queries::failure)?;
        Ok(())
    }
}

/// Another process is writing.
fn is_temporary(code: &str) -> bool {
    const SQLITE_BUSY: i32 = 5;
    const SQLITE_LOCKED: i32 = 6;
    // The lowest byte is the general code.
    code.parse::<i32>().is_ok_and(|code| matches!(code & 0xff, SQLITE_BUSY | SQLITE_LOCKED))
}

/// The format of sqlite-vec.
fn vector_value(vector: &[f32]) -> Vec<u8> {
    vector.iter().flat_map(|value| value.to_le_bytes()).collect()
}

/// Adds sqlite-vec to every connection opened from now on.
#[allow(unsafe_code)]
fn register_vector_functions() {
    type EntryPoint = unsafe extern "C" fn(
        *mut libsqlite3_sys::sqlite3,
        *mut *mut std::ffi::c_char,
        *const libsqlite3_sys::sqlite3_api_routines,
    ) -> std::ffi::c_int;

    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // SAFETY: sqlite3_vec_init is an SQLite extension entry point, so it has the signature
        // of `EntryPoint`, although the crate declares it without arguments.
        unsafe {
            let entry_point = std::mem::transmute::<*const (), EntryPoint>(
                sqlite_vec::sqlite3_vec_init as *const (),
            );
            libsqlite3_sys::sqlite3_auto_extension(Some(entry_point));
        }
    });
}
