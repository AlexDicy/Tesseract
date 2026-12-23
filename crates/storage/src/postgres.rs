use std::time::Duration;

use pgvector::Vector;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use tesseract_core::Result;

use crate::update_failure;

// The same file as in sqlite.rs, compiled for the types below.
#[allow(clippy::duplicate_mod)]
#[path = "queries/mod.rs"]
mod queries;

type Database = sqlx::Postgres;
type Connection = sqlx::PgConnection;
type Row = sqlx::postgres::PgRow;
type Store = PostgresStorage;

const SIMILARITIES: &str = "
    SELECT records.id, 1 - (embeddings.vector <=> $1)
    FROM records JOIN embeddings ON embeddings.record_id = records.id
    WHERE records.workspace_id = $2 AND embeddings.model = $3";

/// How long to try to connect. Short, because a person may be waiting.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

pub struct PostgresStorage {
    pool: PgPool,
}

impl PostgresStorage {
    /// Updates the tables if needed. The server must have the pgvector extension.
    pub async fn connect(url: &str) -> Result<Self> {
        let options = PgPoolOptions::new().acquire_timeout(CONNECT_TIMEOUT);
        let pool = options.connect(url).await.map_err(queries::failure)?;
        sqlx::migrate!("migrations/postgres").run(&pool).await.map_err(update_failure)?;
        Ok(Self { pool })
    }
}

fn is_temporary(code: &str) -> bool {
    let connection_failure = code.starts_with("08");
    let shutting_down_or_starting = code.starts_with("57P0");
    let too_many_connections = code == "53300";
    let conflict = matches!(code, "40001" | "40P01");
    connection_failure || shutting_down_or_starting || too_many_connections || conflict
}

fn vector_value(vector: &[f32]) -> Vector {
    Vector::from(vector.to_vec())
}
