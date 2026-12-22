use pgvector::Vector;
use sqlx::PgPool;
use tesseract_core::{Error, Result};

// The same file as in sqlite.rs, compiled for the types below.
#[allow(clippy::duplicate_mod)]
#[path = "queries.rs"]
mod queries;

type Database = sqlx::Postgres;
type Connection = sqlx::PgConnection;
type Row = sqlx::postgres::PgRow;
type Store = PostgresStorage;

const SIMILARITIES: &str = "
    SELECT records.id, 1 - (embeddings.vector <=> $1)
    FROM records JOIN embeddings ON embeddings.record_id = records.id
    WHERE records.workspace_id = $2 AND embeddings.model = $3";

pub struct PostgresStorage {
    pool: PgPool,
}

impl PostgresStorage {
    /// Updates the tables if needed. The server must have the pgvector extension.
    pub async fn connect(url: &str) -> Result<Self> {
        let pool = PgPool::connect(url).await.map_err(Error::storage)?;
        sqlx::migrate!("migrations/postgres").run(&pool).await.map_err(Error::storage)?;
        Ok(Self { pool })
    }
}

fn vector_value(vector: &[f32]) -> Vector {
    Vector::from(vector.to_vec())
}
