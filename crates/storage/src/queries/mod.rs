mod access_tokens;
mod codes;
mod items;
mod people;
mod photo_search;
mod photos;
mod places;
mod sign_in;
mod trash;
mod versions;

use std::collections::{HashMap, HashSet};

use async_trait::async_trait;
use sqlx::{FromRow, QueryBuilder, Row as _};
use tesseract_core::{
    Embedding, Error, LastChange, Member, Membership, PlaceId, Record, RecordId, RecordPosition,
    Result, Role, SearchIndex, Similarity, Storage, User, UserId, Version, WordMatch, Workspace,
    WorkspaceId,
};
use time::OffsetDateTime;
use uuid::Uuid;

use self::items::set_stock_and_photos;
use self::versions::insert_version;
use super::{Connection, Database, Row, SIMILARITY, Store, is_temporary, vector_value};

/// Databases limit the number of values in one query.
const MAX_VALUES: usize = 1_000;

#[async_trait]
impl Storage for Store {
    async fn ping(&self) -> Result<()> {
        sqlx::query("SELECT 1").execute(&self.pool).await.map_err(failure)?;
        Ok(())
    }

    async fn create_workspace(&self, workspace: &Workspace, owner: UserId) -> Result<bool> {
        let mut transaction = self.pool.begin().await.map_err(failure)?;
        let inserted = insert_workspace(&mut transaction, workspace, owner).await?;
        transaction.commit().await.map_err(failure)?;
        Ok(inserted)
    }

    async fn memberships(&self, user: UserId) -> Result<Vec<Membership>> {
        let rows: Vec<(Uuid, String, String)> = sqlx::query_as(
            "SELECT workspaces.id, workspaces.name, memberships.role
             FROM memberships JOIN workspaces ON workspaces.id = memberships.workspace_id
             WHERE memberships.user_id = $1
             ORDER BY workspaces.id",
        )
        .bind(user.0)
        .fetch_all(&self.pool)
        .await
        .map_err(failure)?;
        rows.into_iter()
            .map(|(id, name, role)| {
                let workspace = Workspace { id: WorkspaceId(id), name };
                Ok(Membership { workspace, role: role_from_name(&role)? })
            })
            .collect()
    }

    async fn members(&self, workspace: WorkspaceId) -> Result<Vec<Member>> {
        let rows: Vec<(Uuid, String, String)> = sqlx::query_as(
            "SELECT users.id, users.name, memberships.role
             FROM memberships JOIN users ON users.id = memberships.user_id
             WHERE memberships.workspace_id = $1
             ORDER BY users.name_lower",
        )
        .bind(workspace.0)
        .fetch_all(&self.pool)
        .await
        .map_err(failure)?;
        rows.into_iter()
            .map(|(id, name, role)| {
                Ok(Member { user: User { id: UserId(id), name }, role: role_from_name(&role)? })
            })
            .collect()
    }

    async fn set_role(&self, workspace: WorkspaceId, user: UserId, role: Role) -> Result<()> {
        let mut connection = self.pool.acquire().await.map_err(failure)?;
        upsert_role(&mut connection, workspace, user, role).await
    }

    async fn remove_member(&self, workspace: WorkspaceId, user: UserId) -> Result<()> {
        sqlx::query("DELETE FROM memberships WHERE workspace_id = $1 AND user_id = $2")
            .bind(workspace.0)
            .bind(user.0)
            .execute(&self.pool)
            .await
            .map_err(failure)?;
        Ok(())
    }

    async fn insert_record(
        &self,
        workspace: WorkspaceId,
        record: &Record,
        versions: &[Version],
        index: SearchIndex<'_>,
    ) -> Result<bool> {
        let mut transaction = self.pool.begin().await.map_err(failure)?;
        let result = sqlx::query(
            "INSERT INTO records (id, workspace_id, text, context, created_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(record.id.0)
        .bind(workspace.0)
        .bind(&record.text)
        .bind(&record.context)
        .bind(record.created_at)
        .bind(record.updated_at)
        .execute(&mut *transaction)
        .await
        .map_err(failure)?;
        if result.rows_affected() == 0 {
            return Ok(false);
        }
        for version in versions {
            insert_version(&mut transaction, record.id, version).await?;
        }
        set_stock_and_photos(&mut transaction, workspace, record).await?;
        insert_words(&mut transaction, workspace, record.id, index.words).await?;
        upsert_embedding(&mut transaction, record, index.embedding).await?;
        transaction.commit().await.map_err(failure)?;
        Ok(true)
    }

    async fn update_record(
        &self,
        workspace: WorkspaceId,
        record: &Record,
        last_change: OffsetDateTime,
        replaced: Option<&Version>,
        index: SearchIndex<'_>,
    ) -> Result<bool> {
        let mut transaction = self.pool.begin().await.map_err(failure)?;
        let result = sqlx::query(
            "UPDATE records SET text = $1, context = $2, updated_at = $3
             WHERE id = $4 AND workspace_id = $5
               AND deleted_at IS NULL AND updated_at = $6",
        )
        .bind(&record.text)
        .bind(&record.context)
        .bind(record.updated_at)
        .bind(record.id.0)
        .bind(workspace.0)
        .bind(last_change)
        .execute(&mut *transaction)
        .await
        .map_err(failure)?;
        if result.rows_affected() == 0 {
            return Ok(false);
        }
        if let Some(version) = replaced {
            insert_version(&mut transaction, record.id, version).await?;
        }
        for outdated in [
            "DELETE FROM record_words WHERE record_id = $1",
            "DELETE FROM embeddings WHERE record_id = $1",
        ] {
            sqlx::query(outdated)
                .bind(record.id.0)
                .execute(&mut *transaction)
                .await
                .map_err(failure)?;
        }
        set_stock_and_photos(&mut transaction, workspace, record).await?;
        insert_words(&mut transaction, workspace, record.id, index.words).await?;
        upsert_embedding(&mut transaction, record, index.embedding).await?;
        transaction.commit().await.map_err(failure)?;
        Ok(true)
    }

    async fn versions(&self, record: RecordId) -> Result<Vec<Version>> {
        self.versions_of(record).await
    }

    async fn workspace_of(&self, record: RecordId) -> Result<Option<WorkspaceId>> {
        let workspace = sqlx::query_scalar("SELECT workspace_id FROM records WHERE id = $1")
            .bind(record.0)
            .fetch_optional(&self.pool)
            .await
            .map_err(failure)?;
        Ok(workspace.map(WorkspaceId))
    }

    async fn move_record(&self, from: WorkspaceId, record: &Record) -> Result<bool> {
        let mut transaction = self.pool.begin().await.map_err(failure)?;
        let result = sqlx::query(
            "UPDATE records SET workspace_id = $1
             WHERE id = $2 AND workspace_id = $3 AND updated_at = $4 AND deleted_at IS NULL",
        )
        .bind(record.workspace.0)
        .bind(record.id.0)
        .bind(from.0)
        .bind(record.updated_at)
        .execute(&mut *transaction)
        .await
        .map_err(failure)?;
        if result.rows_affected() == 0 {
            return Ok(false);
        }
        for follow in [
            "UPDATE record_words SET workspace_id = $1 WHERE record_id = $2",
            "UPDATE photos SET workspace_id = $1 WHERE record_id = $2",
        ] {
            sqlx::query(follow)
                .bind(record.workspace.0)
                .bind(record.id.0)
                .execute(&mut *transaction)
                .await
                .map_err(failure)?;
        }
        set_stock_and_photos(&mut transaction, record.workspace, record).await?;
        transaction.commit().await.map_err(failure)?;
        Ok(true)
    }

    async fn records(&self, workspaces: &[WorkspaceId], ids: &[RecordId]) -> Result<Vec<Record>> {
        let mut records = Vec::with_capacity(ids.len());
        for ids in ids.chunks(MAX_VALUES) {
            let mut query = QueryBuilder::<Database>::new(
                "SELECT id, workspace_id, text, context, created_at, updated_at FROM records
                 WHERE deleted_at IS NULL AND workspace_id",
            );
            push_any_of(&mut query, workspaces.iter().map(|workspace| workspace.0));
            query.push(" AND id");
            push_any_of(&mut query, ids.iter().map(|id| id.0));
            let rows: Vec<RecordRow> =
                query.build_query_as().fetch_all(&self.pool).await.map_err(failure)?;
            records.extend(rows.into_iter().map(|row| row.0));
        }
        self.complete(records).await
    }

    async fn recent_records(
        &self,
        workspace: WorkspaceId,
        places: Option<&[PlaceId]>,
        after: Option<RecordPosition>,
        limit: u32,
    ) -> Result<Vec<Record>> {
        let mut query = QueryBuilder::<Database>::new(
            "SELECT id, workspace_id, text, context, created_at, updated_at FROM records
             WHERE deleted_at IS NULL AND workspace_id = ",
        );
        query.push_bind(workspace.0);
        if let Some(RecordPosition { time, id }) = after {
            query.push(" AND (created_at, id) < (").push_bind(time);
            query.push(", ").push_bind(id.0).push(")");
        }
        if let Some(places) = places {
            query.push(" AND id IN (SELECT record_id FROM stock WHERE place_id");
            push_any_of(&mut query, places.iter().map(|place| place.0));
            query.push(")");
        }
        query.push(" ORDER BY created_at DESC, id DESC LIMIT ").push_bind(i64::from(limit));
        let rows: Vec<RecordRow> =
            query.build_query_as().fetch_all(&self.pool).await.map_err(failure)?;
        self.complete(rows.into_iter().map(|row| row.0).collect()).await
    }

    async fn last_changes(&self, workspaces: &[WorkspaceId]) -> Result<Vec<LastChange>> {
        let mut query = QueryBuilder::<Database>::new(
            "SELECT id, workspace_id, updated_at FROM records
             WHERE deleted_at IS NULL AND workspace_id",
        );
        push_any_of(&mut query, workspaces.iter().map(|workspace| workspace.0));
        let rows: Vec<(Uuid, Uuid, OffsetDateTime)> =
            query.build_query_as().fetch_all(&self.pool).await.map_err(failure)?;
        let changes = rows.into_iter().map(|(record, workspace, time)| LastChange {
            record: RecordId(record),
            workspace: WorkspaceId(workspace),
            time,
        });
        Ok(changes.collect())
    }

    async fn count_records(&self, workspaces: &[WorkspaceId]) -> Result<u64> {
        let mut query = QueryBuilder::<Database>::new(
            "SELECT count(*) FROM records WHERE deleted_at IS NULL AND workspace_id",
        );
        push_any_of(&mut query, workspaces.iter().map(|workspace| workspace.0));
        let count: i64 = query.build_query_scalar().fetch_one(&self.pool).await.map_err(failure)?;
        Ok(count.unsigned_abs())
    }

    async fn items(&self, workspaces: &[WorkspaceId]) -> Result<HashSet<RecordId>> {
        let mut query = QueryBuilder::<Database>::new(
            "SELECT DISTINCT records.id FROM records JOIN stock ON stock.record_id = records.id
             WHERE records.deleted_at IS NULL AND records.workspace_id",
        );
        push_any_of(&mut query, workspaces.iter().map(|workspace| workspace.0));
        let ids: Vec<Uuid> =
            query.build_query_scalar().fetch_all(&self.pool).await.map_err(failure)?;
        Ok(ids.into_iter().map(RecordId).collect())
    }

    async fn similarities(
        &self,
        workspaces: &[WorkspaceId],
        question: Embedding<'_>,
    ) -> Result<Vec<Similarity>> {
        let mut query = QueryBuilder::<Database>::new("SELECT records.id, ");
        query.push(SIMILARITY).push_bind(vector_value(question.vector)).push(
            ") FROM records JOIN embeddings ON embeddings.record_id = records.id
             WHERE records.deleted_at IS NULL AND embeddings.model = ",
        );
        query.push_bind(question.model).push(" AND records.workspace_id");
        push_any_of(&mut query, workspaces.iter().map(|workspace| workspace.0));
        let rows: Vec<(Uuid, f64)> =
            query.build_query_as().fetch_all(&self.pool).await.map_err(failure)?;
        Ok(rows
            .into_iter()
            .map(|(id, value)| Similarity { record: RecordId(id), value: value as f32 })
            .collect())
    }

    async fn word_matches(
        &self,
        workspaces: &[WorkspaceId],
        words: &[String],
    ) -> Result<Vec<WordMatch>> {
        let mut matches = Vec::new();
        for words in words.chunks(MAX_VALUES) {
            let mut query = QueryBuilder::<Database>::new(
                "SELECT word, record_id
                 FROM record_words JOIN records ON records.id = record_words.record_id
                 WHERE records.deleted_at IS NULL AND record_words.workspace_id",
            );
            push_any_of(&mut query, workspaces.iter().map(|workspace| workspace.0));
            query.push(" AND word");
            push_any_of(&mut query, words);
            let rows: Vec<(String, Uuid)> =
                query.build_query_as().fetch_all(&self.pool).await.map_err(failure)?;
            matches.extend(
                rows.into_iter().map(|(word, id)| WordMatch { word, record: RecordId(id) }),
            );
        }
        Ok(matches)
    }

    async fn records_without_embedding(&self, model: &str, limit: u32) -> Result<Vec<Record>> {
        let rows: Vec<RecordRow> = sqlx::query_as(
            "SELECT id, workspace_id, text, context, created_at, updated_at FROM records
             WHERE NOT EXISTS (
                 SELECT 1 FROM embeddings
                 WHERE embeddings.record_id = records.id AND embeddings.model = $1
             )
             LIMIT $2",
        )
        .bind(model)
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await
        .map_err(failure)?;
        self.complete(rows.into_iter().map(|row| row.0).collect()).await
    }

    async fn set_embedding(&self, record: &Record, embedding: Embedding<'_>) -> Result<()> {
        let mut connection = self.pool.acquire().await.map_err(failure)?;
        upsert_embedding(&mut connection, record, embedding).await
    }

    async fn embedding_counts(&self) -> Result<HashMap<String, u64>> {
        let counts: Vec<(String, i64)> =
            sqlx::query_as("SELECT model, count(*) FROM embeddings GROUP BY model")
                .fetch_all(&self.pool)
                .await
                .map_err(failure)?;
        Ok(counts.into_iter().map(|(model, count)| (model, count.unsigned_abs())).collect())
    }

    async fn delete_other_embeddings(&self, model: &str) -> Result<()> {
        sqlx::query("DELETE FROM embeddings WHERE model <> $1")
            .bind(model)
            .execute(&self.pool)
            .await
            .map_err(failure)?;
        Ok(())
    }
}

/// Continues a condition after the name of a column. There must be at least one value.
fn push_any_of<'a, T>(query: &mut QueryBuilder<Database>, values: impl IntoIterator<Item = T>)
where
    T: sqlx::Encode<'a, Database> + sqlx::Type<Database> + 'a,
{
    query.push(" IN (");
    let mut list = query.separated(", ");
    for value in values {
        list.push_bind(value);
    }
    query.push(")");
}

pub fn failure(error: sqlx::Error) -> Error {
    let temporary = match &error {
        sqlx::Error::Io(_) | sqlx::Error::PoolTimedOut => true,
        sqlx::Error::Database(cause) => cause.code().is_some_and(|code| is_temporary(&code)),
        _ => false,
    };
    if temporary { Error::unavailable(error) } else { Error::storage(error) }
}

async fn insert_workspace(
    connection: &mut Connection,
    workspace: &Workspace,
    owner: UserId,
) -> Result<bool> {
    let result = sqlx::query(
        "INSERT INTO workspaces (id, name) VALUES ($1, $2) ON CONFLICT (id) DO NOTHING",
    )
    .bind(workspace.id.0)
    .bind(&workspace.name)
    .execute(&mut *connection)
    .await
    .map_err(failure)?;
    if result.rows_affected() == 0 {
        return Ok(false);
    }
    upsert_role(connection, workspace.id, owner, Role::Owner).await?;
    Ok(true)
}

async fn upsert_role(
    connection: &mut Connection,
    workspace: WorkspaceId,
    user: UserId,
    role: Role,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO memberships (user_id, workspace_id, role) VALUES ($1, $2, $3)
         ON CONFLICT (user_id, workspace_id) DO UPDATE SET role = excluded.role",
    )
    .bind(user.0)
    .bind(workspace.0)
    .bind(role_name(role))
    .execute(connection)
    .await
    .map_err(failure)?;
    Ok(())
}

async fn insert_words(
    connection: &mut Connection,
    workspace: WorkspaceId,
    record: RecordId,
    words: &[String],
) -> Result<()> {
    for words in words.chunks(MAX_VALUES) {
        QueryBuilder::<Database>::new("INSERT INTO record_words (workspace_id, word, record_id) ")
            .push_values(words, |mut row, word| {
                row.push_bind(workspace.0).push_bind(word).push_bind(record.0);
            })
            .build()
            .execute(&mut *connection)
            .await
            .map_err(failure)?;
    }
    Ok(())
}

/// Does nothing if the record was deleted in the meantime.
async fn upsert_embedding(
    connection: &mut Connection,
    record: &Record,
    embedding: Embedding<'_>,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO embeddings (record_id, model, vector)
         SELECT id, $1, $2 FROM records WHERE id = $3 AND updated_at = $4
         ON CONFLICT (record_id, model) DO UPDATE SET vector = excluded.vector",
    )
    .bind(embedding.model)
    .bind(vector_value(embedding.vector))
    .bind(record.id.0)
    .bind(record.updated_at)
    .execute(connection)
    .await
    .map_err(failure)?;
    Ok(())
}

/// Without stock and photos.
struct RecordRow(Record);

impl FromRow<'_, Row> for RecordRow {
    fn from_row(row: &Row) -> sqlx::Result<Self> {
        Ok(Self(Record {
            id: RecordId(row.try_get("id")?),
            workspace: WorkspaceId(row.try_get("workspace_id")?),
            text: row.try_get("text")?,
            context: row.try_get("context")?,
            stock: Vec::new(),
            photos: Vec::new(),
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
