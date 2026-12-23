use std::collections::BTreeMap;

use futures_util::TryStreamExt;
use futures_util::stream::BoxStream;
use pgvector::Vector;
use sqlx::{AssertSqlSafe, PgConnection, SqliteConnection};
use tesseract_core::{Error, Result};
use uuid::Uuid;

use crate::{PostgresStorage, SqliteStorage};

/// Everything that refers to others comes after them.
const TABLES: &[&str] = &[
    "users",
    "workspaces",
    "memberships",
    "invitations",
    "sign_ins",
    "sessions",
    "access_tokens",
    "access_token_workspaces",
    "places",
    "records",
    "record_words",
    "embeddings",
    "record_versions",
    "stock",
    "photos",
    "photo_codes",
    "photo_embeddings",
];
const MAX_ROWS: usize = 500;

struct Column {
    name: String,
    postgres_type: String,
}

/// Copies all tables to a PostgreSQL database without users, or changes nothing there if it fails.
/// Returns the number of records, with those in the trash.
pub async fn copy_to_postgres(from: &SqliteStorage, to: &PostgresStorage) -> Result<i64> {
    // Sees no later changes to any table.
    let mut from = from.pool.begin().await.map_err(Error::storage)?;
    let mut to = to.pool.begin().await.map_err(Error::storage)?;
    let is_used: bool = sqlx::query_scalar("SELECT EXISTS (SELECT * FROM users)")
        .fetch_one(&mut *to)
        .await
        .map_err(Error::storage)?;
    if is_used {
        return Err(Error::Invalid("the PostgreSQL database already has users"));
    }
    let mut columns = columns(&mut to).await.map_err(Error::storage)?;
    for table in TABLES {
        let columns = columns.remove(*table).unwrap_or_default();
        copy_table(&mut from, &mut to, table, &columns).await.map_err(Error::storage)?;
    }
    if let Some(table) = columns.keys().next() {
        return Err(Error::storage(format!("the table {table} would be missing")));
    }
    let records = sqlx::query_scalar("SELECT count(*) FROM records")
        .fetch_one(&mut *to)
        .await
        .map_err(Error::storage)?;
    to.commit().await.map_err(Error::storage)?;
    Ok(records)
}

async fn columns(to: &mut PgConnection) -> sqlx::Result<BTreeMap<String, Vec<Column>>> {
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT table_name::text, column_name::text, udt_name::text
         FROM information_schema.columns JOIN information_schema.tables
             USING (table_schema, table_name)
         WHERE table_schema = current_schema() AND table_type = 'BASE TABLE'
             AND table_name <> '_sqlx_migrations'
         ORDER BY table_name, ordinal_position",
    )
    .fetch_all(to)
    .await?;
    let mut tables = BTreeMap::<_, Vec<_>>::new();
    for (table, name, postgres_type) in rows {
        tables.entry(table).or_default().push(Column { name, postgres_type });
    }
    Ok(tables)
}

async fn copy_table(
    from: &mut SqliteConnection,
    to: &mut PgConnection,
    table: &str,
    columns: &[Column],
) -> sqlx::Result<()> {
    match table {
        "embeddings" => return copy_vectors(from, to, table, "record_id").await,
        "photo_embeddings" => return copy_vectors(from, to, table, "photo_id").await,
        _ => {}
    }
    // PostgreSQL turns the text and numbers of JSON into the types of its columns.
    let values: Vec<_> = columns.iter().map(json_value).collect();
    let select = format!("SELECT json_object({}) FROM {table}", values.join(", "));
    let names: Vec<_> = columns.iter().map(|column| column.name.as_str()).collect();
    let names = names.join(", ");
    let insert = format!(
        "INSERT INTO {table} ({names})
         SELECT {names} FROM json_populate_recordset(NULL::{table}, $1::json)"
    );
    // Places can come before the one they are in, which is only checked after each statement.
    let max_rows = if table == "places" { usize::MAX } else { MAX_ROWS };
    let mut rows = sqlx::query_scalar::<_, String>(AssertSqlSafe(select)).fetch(from);
    loop {
        let batch = next_rows(&mut rows, max_rows).await?;
        if batch.is_empty() {
            return Ok(());
        }
        let batch = format!("[{}]", batch.join(","));
        sqlx::query(AssertSqlSafe(&*insert)).bind(batch).execute(&mut *to).await?;
    }
}

fn json_value(Column { name, postgres_type }: &Column) -> String {
    let value = match postgres_type.as_str() {
        "uuid" => format!("iif({name} IS NULL, NULL, hex({name}))"),
        "bytea" => format!("iif({name} IS NULL, NULL, '\\x' || hex({name}))"),
        "jsonb" => format!("json({name})"),
        _ => name.clone(),
    };
    format!("'{name}', {value}")
}

/// As numbers, because SQLite writes them to JSON with less precision.
async fn copy_vectors(
    from: &mut SqliteConnection,
    to: &mut PgConnection,
    table: &str,
    id: &str,
) -> sqlx::Result<()> {
    let select = format!("SELECT {id}, model, vector FROM {table}");
    let insert = format!(
        "INSERT INTO {table} ({id}, model, vector)
         SELECT * FROM unnest($1::uuid[], $2::text[], $3::vector[])"
    );
    let mut rows = sqlx::query_as::<_, (Uuid, String, Vec<u8>)>(AssertSqlSafe(select)).fetch(from);
    loop {
        let batch = next_rows(&mut rows, MAX_ROWS).await?;
        if batch.is_empty() {
            return Ok(());
        }
        let (mut ids, mut models, mut vectors) = (Vec::new(), Vec::new(), Vec::new());
        for (id, model, vector) in batch {
            let (numbers, _) = vector.as_chunks();
            let numbers: Vec<_> = numbers.iter().copied().map(f32::from_le_bytes).collect();
            ids.push(id);
            models.push(model);
            vectors.push(Vector::from(numbers));
        }
        sqlx::query(AssertSqlSafe(&*insert))
            .bind(ids)
            .bind(models)
            .bind(vectors)
            .execute(&mut *to)
            .await?;
    }
}

/// Empty after the last one.
async fn next_rows<Row>(
    rows: &mut BoxStream<'_, sqlx::Result<Row>>,
    limit: usize,
) -> sqlx::Result<Vec<Row>> {
    let mut batch = Vec::new();
    while batch.len() < limit
        && let Some(row) = rows.try_next().await?
    {
        batch.push(row);
    }
    Ok(batch)
}
