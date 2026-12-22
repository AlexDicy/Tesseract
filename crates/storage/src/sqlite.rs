use std::collections::HashSet;
use std::path::Path;
use std::sync::Once;

use async_trait::async_trait;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteRow};
use sqlx::{FromRow, QueryBuilder, Row, Sqlite, SqliteConnection, SqlitePool};
use tesseract_core::{
    Embedding, Error, Membership, Record, RecordId, Result, Role, Similarity, Storage, User,
    UserId, Workspace, WorkspaceId,
};
use uuid::Uuid;

const MAX_IDS_PER_QUERY: usize = 500;

/// The file must be on a local disk: write-ahead logging does not work on a network share.
pub struct SqliteStorage {
    pool: SqlitePool,
}

impl SqliteStorage {
    /// Creates the file and updates the tables if needed.
    pub async fn open(path: &Path) -> Result<Self> {
        register_vector_functions();
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .foreign_keys(true);
        let pool = SqlitePoolOptions::new().connect_with(options).await.map_err(Error::storage)?;
        sqlx::migrate!("migrations/sqlite").run(&pool).await.map_err(Error::storage)?;
        Ok(Self { pool })
    }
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

#[async_trait]
impl Storage for SqliteStorage {
    async fn create_user(&self, user: &User, workspace: &Workspace) -> Result<()> {
        let mut transaction = self.pool.begin().await.map_err(Error::storage)?;
        sqlx::query("INSERT INTO users (id, name) VALUES (?, ?)")
            .bind(user.id.0)
            .bind(&user.name)
            .execute(&mut *transaction)
            .await
            .map_err(|error| match error.as_database_error() {
                Some(cause) if cause.is_unique_violation() => Error::AlreadyExists("user"),
                _ => Error::storage(error),
            })?;
        insert_workspace(&mut transaction, workspace, user.id).await?;
        transaction.commit().await.map_err(Error::storage)
    }

    async fn user_by_name(&self, name: &str) -> Result<Option<User>> {
        let row: Option<(Uuid, String)> =
            sqlx::query_as("SELECT id, name FROM users WHERE name = ?")
                .bind(name)
                .fetch_optional(&self.pool)
                .await
                .map_err(Error::storage)?;
        Ok(row.map(|(id, name)| User { id: UserId(id), name }))
    }

    async fn create_workspace(&self, workspace: &Workspace, owner: UserId) -> Result<()> {
        let mut transaction = self.pool.begin().await.map_err(Error::storage)?;
        insert_workspace(&mut transaction, workspace, owner).await?;
        transaction.commit().await.map_err(Error::storage)
    }

    async fn memberships(&self, user: UserId) -> Result<Vec<Membership>> {
        let rows: Vec<(Uuid, String, String)> = sqlx::query_as(
            "SELECT workspaces.id, workspaces.name, memberships.role
             FROM memberships JOIN workspaces ON workspaces.id = memberships.workspace_id
             WHERE memberships.user_id = ?
             ORDER BY workspaces.id",
        )
        .bind(user.0)
        .fetch_all(&self.pool)
        .await
        .map_err(Error::storage)?;
        rows.into_iter()
            .map(|(id, name, role)| {
                Ok(Membership {
                    workspace: Workspace { id: WorkspaceId(id), name },
                    role: role_from_name(&role)?,
                })
            })
            .collect()
    }

    async fn set_role(&self, workspace: WorkspaceId, user: UserId, role: Role) -> Result<()> {
        let mut connection = self.pool.acquire().await.map_err(Error::storage)?;
        upsert_role(&mut connection, workspace, user, role).await
    }

    async fn insert_record(
        &self,
        workspace: WorkspaceId,
        record: &Record,
        embedding: Embedding<'_>,
    ) -> Result<()> {
        let mut transaction = self.pool.begin().await.map_err(Error::storage)?;
        sqlx::query(
            "INSERT INTO records (id, workspace_id, text, context, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(record.id.0)
        .bind(workspace.0)
        .bind(&record.text)
        .bind(&record.context)
        .bind(record.created_at)
        .bind(record.updated_at)
        .execute(&mut *transaction)
        .await
        .map_err(Error::storage)?;
        upsert_embedding(&mut transaction, record.id, embedding).await?;
        transaction.commit().await.map_err(Error::storage)
    }

    async fn update_record(
        &self,
        workspace: WorkspaceId,
        record: &Record,
        embedding: Embedding<'_>,
    ) -> Result<bool> {
        let mut transaction = self.pool.begin().await.map_err(Error::storage)?;
        let result = sqlx::query(
            "UPDATE records SET text = ?, context = ?, updated_at = ?
             WHERE id = ? AND workspace_id = ?",
        )
        .bind(&record.text)
        .bind(&record.context)
        .bind(record.updated_at)
        .bind(record.id.0)
        .bind(workspace.0)
        .execute(&mut *transaction)
        .await
        .map_err(Error::storage)?;
        if result.rows_affected() == 0 {
            return Ok(false);
        }
        upsert_embedding(&mut transaction, record.id, embedding).await?;
        transaction.commit().await.map_err(Error::storage)?;
        Ok(true)
    }

    async fn delete_record(&self, workspace: WorkspaceId, record: RecordId) -> Result<bool> {
        let result = sqlx::query("DELETE FROM records WHERE id = ? AND workspace_id = ?")
            .bind(record.0)
            .bind(workspace.0)
            .execute(&self.pool)
            .await
            .map_err(Error::storage)?;
        Ok(result.rows_affected() > 0)
    }

    async fn records(&self, workspace: WorkspaceId, ids: &[RecordId]) -> Result<Vec<Record>> {
        let mut records = Vec::with_capacity(ids.len());
        for ids in ids.chunks(MAX_IDS_PER_QUERY) {
            let mut query = QueryBuilder::<Sqlite>::new(
                "SELECT id, text, context, created_at, updated_at FROM records
                 WHERE workspace_id = ",
            );
            query.push_bind(workspace.0).push(" AND id IN (");
            let mut list = query.separated(", ");
            for id in ids {
                list.push_bind(id.0);
            }
            query.push(")");
            let rows: Vec<RecordRow> =
                query.build_query_as().fetch_all(&self.pool).await.map_err(Error::storage)?;
            records.extend(rows.into_iter().map(|row| row.0));
        }
        Ok(records)
    }

    async fn recent_records(&self, workspace: WorkspaceId, limit: u32) -> Result<Vec<Record>> {
        // Ids sort by creation time.
        let rows: Vec<RecordRow> = sqlx::query_as(
            "SELECT id, text, context, created_at, updated_at FROM records
             WHERE workspace_id = ? ORDER BY id DESC LIMIT ?",
        )
        .bind(workspace.0)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(Error::storage)?;
        Ok(rows.into_iter().map(|row| row.0).collect())
    }

    async fn count_records(&self, workspace: WorkspaceId) -> Result<u64> {
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM records WHERE workspace_id = ?")
            .bind(workspace.0)
            .fetch_one(&self.pool)
            .await
            .map_err(Error::storage)?;
        Ok(count.unsigned_abs())
    }

    async fn similarities(
        &self,
        workspace: WorkspaceId,
        question: Embedding<'_>,
    ) -> Result<Vec<Similarity>> {
        let rows: Vec<(Uuid, f64)> = sqlx::query_as(
            "SELECT records.id, 1 - vec_distance_cosine(embeddings.vector, ?)
             FROM records JOIN embeddings ON embeddings.record_id = records.id
             WHERE records.workspace_id = ? AND embeddings.model = ?",
        )
        .bind(to_bytes(question.vector))
        .bind(workspace.0)
        .bind(question.model)
        .fetch_all(&self.pool)
        .await
        .map_err(Error::storage)?;
        Ok(rows
            .into_iter()
            .map(|(id, value)| Similarity { record: RecordId(id), value: value as f32 })
            .collect())
    }

    async fn records_with_words(
        &self,
        workspace: WorkspaceId,
        words: &[String],
    ) -> Result<Vec<HashSet<RecordId>>> {
        let mut matches = Vec::with_capacity(words.len());
        for word in words {
            let ids: Vec<Uuid> = sqlx::query_scalar(
                "SELECT records.id
                 FROM record_words JOIN records ON records.number = record_words.rowid
                 WHERE record_words MATCH ? AND records.workspace_id = ?",
            )
            .bind(as_phrase(word))
            .bind(workspace.0)
            .fetch_all(&self.pool)
            .await
            .map_err(Error::storage)?;
            matches.push(ids.into_iter().map(RecordId).collect());
        }
        Ok(matches)
    }

    async fn records_without_embedding(&self, model: &str, limit: u32) -> Result<Vec<Record>> {
        let rows: Vec<RecordRow> = sqlx::query_as(
            "SELECT id, text, context, created_at, updated_at FROM records
             WHERE NOT EXISTS (
                 SELECT 1 FROM embeddings
                 WHERE embeddings.record_id = records.id AND embeddings.model = ?
             )
             LIMIT ?",
        )
        .bind(model)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(Error::storage)?;
        Ok(rows.into_iter().map(|row| row.0).collect())
    }

    async fn set_embedding(&self, record: RecordId, embedding: Embedding<'_>) -> Result<()> {
        let mut connection = self.pool.acquire().await.map_err(Error::storage)?;
        upsert_embedding(&mut connection, record, embedding).await
    }
}

async fn insert_workspace(
    connection: &mut SqliteConnection,
    workspace: &Workspace,
    owner: UserId,
) -> Result<()> {
    sqlx::query("INSERT INTO workspaces (id, name) VALUES (?, ?)")
        .bind(workspace.id.0)
        .bind(&workspace.name)
        .execute(&mut *connection)
        .await
        .map_err(Error::storage)?;
    upsert_role(connection, workspace.id, owner, Role::Owner).await
}

async fn upsert_role(
    connection: &mut SqliteConnection,
    workspace: WorkspaceId,
    user: UserId,
    role: Role,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO memberships (user_id, workspace_id, role) VALUES (?, ?, ?)
         ON CONFLICT DO UPDATE SET role = excluded.role",
    )
    .bind(user.0)
    .bind(workspace.0)
    .bind(role_name(role))
    .execute(connection)
    .await
    .map_err(Error::storage)?;
    Ok(())
}

/// Does nothing if the record was deleted in the meantime.
async fn upsert_embedding(
    connection: &mut SqliteConnection,
    record: RecordId,
    embedding: Embedding<'_>,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO embeddings (record_id, model, vector)
         SELECT id, ?, ? FROM records WHERE id = ?
         ON CONFLICT DO UPDATE SET model = excluded.model, vector = excluded.vector",
    )
    .bind(embedding.model)
    .bind(to_bytes(embedding.vector))
    .bind(record.0)
    .execute(connection)
    .await
    .map_err(Error::storage)?;
    Ok(())
}

struct RecordRow(Record);

impl FromRow<'_, SqliteRow> for RecordRow {
    fn from_row(row: &SqliteRow) -> sqlx::Result<Self> {
        Ok(Self(Record {
            id: RecordId(row.try_get("id")?),
            text: row.try_get("text")?,
            context: row.try_get("context")?,
            created_at: row.try_get("created_at")?,
            updated_at: row.try_get("updated_at")?,
        }))
    }
}

fn role_name(role: Role) -> &'static str {
    match role {
        Role::Reader => "reader",
        Role::Editor => "editor",
        Role::Owner => "owner",
    }
}

fn role_from_name(name: &str) -> Result<Role> {
    match name {
        "reader" => Ok(Role::Reader),
        "editor" => Ok(Role::Editor),
        "owner" => Ok(Role::Owner),
        _ => Err(Error::storage(format!("unknown role: {name}"))),
    }
}

/// The format of sqlite-vec.
fn to_bytes(vector: &[f32]) -> Vec<u8> {
    vector.iter().flat_map(|value| value.to_le_bytes()).collect()
}

/// Keeps FTS5 from reading a word such as NOT as a command.
fn as_phrase(word: &str) -> String {
    format!("\"{}\"", word.replace('"', "\"\""))
}
